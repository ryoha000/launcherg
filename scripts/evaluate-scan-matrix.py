"""Compare local scanner variants against an isolated SQLite backup.

Build the Rust example via `task build:scan-matrix` first. The input database is
opened read-only; generated paths and results belong in a private output folder.
"""
import argparse
import collections
import csv
import json
import os
from pathlib import Path
import sqlite3
import subprocess


def key(path):
    return os.path.normcase(os.path.normpath(str(path)))


def helper(path):
    stem = Path(path).stem.casefold()
    return stem.startswith(("unins", "uninst", "_uninst", "vc_redist", "unitycrashhandler")) or stem in {
        "dxsetup", "supporttools", "filescheck", "filecheck", "filechk", "enginesetting", "updchk", "syscfg", "tracelog"
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("database", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--reuse", action="store_true", help="recompute statistics from existing results")
    parser.add_argument("--labels-from", type=Path, help="use labels fixed by the baseline run")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    db = sqlite3.connect(args.database.resolve().as_uri() + "?mode=ro", uri=True)
    rows = db.execute("""SELECT m.erogamescape_id, p.path FROM work_erogamescape_map m
        JOIN (SELECT work_id, original_path AS path FROM work_installs
              UNION SELECT work_id, lnk_path AS path FROM work_lnks) p ON p.work_id=m.work_id""").fetchall()
    caches = [row[0] for row in db.execute("SELECT path FROM explored_caches")]
    cached_paths = {key(p) for p in caches if p}
    db.close()
    labels = collections.defaultdict(set)
    paths = {}
    for egs_id, path in rows:
        if path and Path(path).suffix.casefold() in {".exe", ".lnk"} and Path(path).is_file():
            labels[key(path)].add(egs_id)
            paths[key(path)] = path
    for path in caches:
        if path and Path(path).suffix.casefold() in {".exe", ".lnk"} and Path(path).is_file():
            paths[key(path)] = path
    ordered = [paths[k] for k in sorted(paths)]
    paths_file = args.output / "paths.json"
    if args.reuse:
        previous = json.loads(paths_file.read_text(encoding="utf-8"))
        if [key(p) for p in previous] != [key(p) for p in ordered]:
            raise RuntimeError("Inputs changed; a new evaluation is required")
    else:
        paths_file.write_text(json.dumps(ordered, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"existing unique inputs: {len(ordered)}, direct registered labels: {len(labels)}", flush=True)
    executable = Path(__file__).resolve().parent.parent / "src-tauri/target/debug/examples/evaluate_scan.exe"
    raw = args.output / "matrix-results.jsonl"
    if not args.reuse:
        with raw.open("w", encoding="utf-8", newline="\n") as output:
            subprocess.run([str(executable), str(args.database.resolve()), str((args.output / 'paths.json').resolve())],
                           stdout=output, check=True)
    records = [json.loads(line) for line in raw.read_text(encoding="utf-8").splitlines() if line.strip()]
    if len(records) != len(ordered) or any(len(row['variants']) != 64 for row in records):
        raise RuntimeError("Incomplete matrix output")
    # Resolve registered shortcuts using OS-provided targets, then propagate only
    # targets associated with a single EGS ID. The database remains a proxy label.
    targets = collections.defaultdict(set)
    for record in records:
        direct = labels.get(key(record['path']), set())
        target = record['variants'][0]['diagnostic'].get('target')
        if target:
            targets[key(target)].update(direct)
    stats = [collections.Counter() for _ in range(64)]
    by_work = [collections.defaultdict(set) for _ in range(64)]
    examples = [[] for _ in range(64)]
    label_stats = collections.Counter()
    fixed_labels = json.loads(args.labels_from.read_text(encoding='utf-8')) if args.labels_from else None
    case_labels = {}
    for record in records:
        path = record['path']
        direct = labels.get(key(path), set())
        target = record['variants'][0]['diagnostic'].get('target')
        candidate_labels = direct or (targets.get(key(target), set()) if target else set())
        if fixed_labels is not None:
            saved = fixed_labels[key(path)]
            category, truth, target = saved['category'], saved['truth'], saved['target']
        elif helper(path) or target and helper(target):
            truth = None
            category = 'helper_heuristic'
        elif len(candidate_labels) == 1:
            truth = next(iter(candidate_labels))
            category = 'registered'
        elif candidate_labels:
            truth = None
            category = 'conflicting_registration'
        else:
            truth = None
            category = 'unlabeled'
        case_labels[key(path)] = {'category': category, 'truth': truth, 'target': target}
        label_stats[category] += 1
        for item in record['variants']:
            bits, selected = item['bits'], item['egsId']
            stat = stats[bits]
            if selected is not None:
                stat['selected_total'] += 1
                if key(path) in cached_paths:
                    stat['selected_cached'] += 1
            if category == 'registered':
                stat['registered_total'] += 1
                by_work[bits][truth].add(selected)
                if selected == truth:
                    stat['agree'] += 1
                    if key(path) in cached_paths:
                        stat['agree_cached'] += 1
                elif selected is None:
                    stat['miss'] += 1
                else:
                    stat['disagree'] += 1
                    if len(examples[bits]) < 30:
                        examples[bits].append({'path': path, 'expected': truth, 'selected': selected,
                                               'reason': item['diagnostic']['reason']})
            elif category == 'helper_heuristic':
                stat['helper_total'] += 1
                if selected is not None:
                    stat['helper_sources_selected'] += 1
                    selected_path = item.get('selectedPath')
                    if selected_path and (helper(selected_path) or selected_path.lower().endswith('.lnk') and target and helper(target)):
                        stat['helper_as_launch'] += 1
            elif category == 'unlabeled' and selected is not None:
                stat['unlabeled_selected'] += 1
    for i, mapping in enumerate(by_work):
        stats[i]['works_total'] = len(mapping)
        for truth, predictions in mapping.items():
            if truth in predictions:
                stats[i]['works_agree'] += 1
            elif any(value is not None for value in predictions):
                stats[i]['works_disagree'] += 1
            else:
                stats[i]['works_miss'] += 1
    metrics = ['registered_total', 'agree', 'disagree', 'miss', 'works_total', 'works_agree', 'works_disagree', 'works_miss', 'helper_total', 'helper_sources_selected', 'helper_as_launch', 'unlabeled_selected', 'selected_total', 'selected_cached', 'agree_cached']
    with (args.output / 'matrix.csv').open('w', encoding='utf-8-sig', newline='') as f:
        writer = csv.writer(f); writer.writerow(['bits', 'fuzzy', 'single_source', 'allow_variant', 'choose_best', 'prefer_existing', 'filter_helpers', *metrics])
        for i, s in enumerate(stats):
            writer.writerow([i, *[int(bool(i & bit)) for bit in (1, 2, 4, 8, 16, 32)], *[s[m] for m in metrics]])
    (args.output / 'mismatch-examples.json').write_text(json.dumps(examples, ensure_ascii=False, indent=2), encoding='utf-8')
    (args.output / 'case-labels.json').write_text(json.dumps(case_labels, ensure_ascii=False, indent=2), encoding='utf-8')
    (args.output / 'dataset-summary.json').write_text(json.dumps({'inputs': len(records), 'labels': label_stats}, ensure_ascii=False, indent=2), encoding='utf-8')
    print('labels:', dict(label_stats))
    for i, s in enumerate(stats):
        print(f"{i:02d} paths={s['agree']}/{s['disagree']}/{s['miss']} works={s['works_agree']}/{s['works_disagree']}/{s['works_miss']} helper_as_launch={s['helper_as_launch']} unlabeled_selected={s['unlabeled_selected']}")
    print('output:', args.output)


if __name__ == '__main__':
    main()
