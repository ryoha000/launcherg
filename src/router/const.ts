import type { Descriptor } from './registry'
import { keyedTab, pathParamExtractor, queryParamExtractor, singletonTab } from '@/store/tabs/schema'
import ExtensionLog from '@/views/Debug/ExtensionLog.svelte'
import Help from '@/views/Help.svelte'
import Home from '@/views/Home.svelte'
import ImageQueue from '@/views/ImageQueue.svelte'
import Memo from '@/views/Memo.svelte'
import MyBest from '@/views/MyBest.svelte'
import PlayHistory from '@/views/PlayHistory.svelte'
import Recommendations from '@/views/Recommendations.svelte'
import Settings from '@/views/Settings.svelte'
import StoreMapped from '@/views/StoreMapped.svelte'
import Work from '@/views/Work.svelte'

export const ROUTE_REGISTRY = [
  {
    kind: 'home',
    pathTemplate: '/',
    component: Home,
    tab: { mode: 'none' },
  },
  {
    kind: 'works',
    pathTemplate: '/works/:id([^?]*)',
    component: Work,
    icon: 'i-material-symbols-computer-outline-rounded',
    tab: keyedTab(pathParamExtractor('id'), queryParamExtractor('gamename')),
  },
  {
    kind: 'memos',
    pathTemplate: '/memos/:id([^?]*)',
    component: Memo,
    icon: 'i-material-symbols-drive-file-rename-outline',
    tab: keyedTab(
      pathParamExtractor('id'),
      queryParamExtractor('gamename', v => `メモ - ${v}`),
    ),
  },
  {
    kind: 'my-best',
    pathTemplate: '/my-best',
    component: MyBest,
    icon: 'i-material-symbols-trophy-outline-rounded',
    tab: singletonTab('マイベスト'),
  },
  {
    kind: 'recommendations',
    pathTemplate: '/recommendations',
    component: Recommendations,
    icon: 'i-material-symbols-auto-awesome-rounded',
    tab: singletonTab('おすすめ'),
  },
  {
    kind: 'play-history',
    pathTemplate: '/play-history',
    component: PlayHistory,
    icon: 'i-material-symbols-bar-chart-rounded',
    tab: singletonTab('プレイ記録'),
  },
  {
    kind: 'settings',
    pathTemplate: '/settings',
    component: Settings,
    icon: 'i-material-symbols-settings-outline-rounded',
    tab: singletonTab('設定'),
  },
  {
    kind: 'image-queue',
    pathTemplate: '/image-queue',
    component: ImageQueue,
    icon: 'i-material-symbols-image-outline',
    tab: singletonTab('画像保存キュー'),
  },
  {
    kind: 'store-mapped',
    pathTemplate: '/store-mapped',
    component: StoreMapped,
    icon: 'i-material-symbols-checklist',
    tab: singletonTab('ダウンロード購入作品の管理'),
  },
  {
    kind: 'help',
    pathTemplate: '/help',
    component: Help,
    icon: 'i-material-symbols-help-outline-rounded',
    tab: singletonTab('ヘルプ'),
  },
  {
    kind: 'integration-log',
    pathTemplate: '/help/browser-log',
    component: ExtensionLog,
    icon: 'i-material-symbols-bug-report-outline-rounded',
    tab: singletonTab('ブラウザ連携の詳細ログ'),
  },
] as const satisfies readonly Descriptor[]
