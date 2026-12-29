import type { AllGameCacheOne } from '@/lib/types'
import { invoke } from '@tauri-apps/api/core'

export interface PlayRecord {
  workId: string
  session: string
  day: string
  first: string | null
  last: string | null
  seconds: number
  active: boolean
  started: boolean
  legacy: boolean
}

export const commandGetPlayRecords = (workId?: string) => invoke<PlayRecord[]>('get_play_records', { workId })
export const commandGetPlayRecording = () => invoke<boolean>('get_play_recording')
export const commandSetPlayRecording = (enabled: boolean) => invoke<boolean>('set_play_recording', { enabled })

export async function commandCreateElementsInPc(exploreDirPaths: string[], useCache: boolean) {
  return await invoke<string[]>('create_elements_in_pc', {
    exploreDirPaths,
    useCache,
  })
}

export async function commandScanStart(roots: string[], useCache: boolean) {
  return await invoke<string[]>('scan_start', {
    roots,
    useCache,
  })
}

export async function commandGetNearestKeyAndDistance(key: string, calculateDistanceKv: [string, string][]) {
  return await invoke<[string, number]>('get_nearest_key_and_distance', {
    key,
    calculateDistanceKv,
  })
}

export function commandUploadImage(id: string, png: ArrayBuffer) {
  return invoke<string>('upload_image', png, { headers: { 'x-work-id': id } })
}

export type WorkPathInput
  = | { type: 'exe', exePath: string }
    | { type: 'lnk', lnkPath: string }

export async function commandRegisterWorkFromPath(arg: {
  path: WorkPathInput
  gameCache: AllGameCacheOne
}) {
  return await invoke<void>('register_work_from_path', arg)
}

export async function commandUpdateWorkCatalog(workId: string, gameCache: AllGameCacheOne) {
  return await invoke<void>('update_work_catalog', { workId, gameCache })
}

export async function commandGetDefaultImportDirs() {
  return await invoke<string[]>('get_default_import_dirs', {})
}

export interface LaunchHold {
  message: string
  canOffline?: boolean
  conflict?: boolean
  synced?: string
}

export interface TabletDownload {
  id: string
  state: string
  message: string
  received: number
  total: number
  speed: number
}

export interface TabletInstall {
  id: string
  links: number[]
  available: boolean
  bytes: number
  syncGameId?: string
  save?: { state: string, message?: string, synced?: string, revision?: string }
}

export interface TabletGame {
  id: string
  workId: string
  title: string
  syncGameId: string
  played: number
  save?: TabletInstall['save']
}

export type TabletOrder = 'download' | 'pause' | 'resume' | 'cancel'
export type TabletAction = { op: 'start' | 'pair' | 'cancelPair' | 'revoke' | 'refresh' | 'openSettings' }
  | { op: 'order', id: string, action: TabletOrder }

export interface TabletStatus {
  ok: boolean
  installed?: boolean
  paired: boolean
  online: boolean
  usb?: boolean
  device?: string
  cloud?: string
  drive?: boolean
  seen?: number
  count?: number
  total?: number
  revision?: string
  historyRevision?: number
  error?: string
  orders: { id: string, action: TabletOrder }[]
  titles: Record<string, string>
  items: TabletInstall[]
  onDevice?: TabletGame[]
  report?: {
    route: string
    installed: string[]
    localOnly?: { title: string, syncGameId?: string }[]
    free: number
    downloads: TabletDownload[]
    autoSync?: boolean
    revisions?: Record<string, string>
    pending?: string[]
    conflicts?: string[]
  }
}

export function commandTabletStatus(work?: string) {
  return invoke<TabletStatus>('tablet_link', { action: { op: 'status', work } })
}
export function commandTabletAction(action: TabletAction) {
  return invoke<{ ok: boolean, image?: string, expires?: number }>('tablet_link', { action })
}

export async function commandLaunchWork(isRunAsAdmin: boolean, workLnkId: number, offline = false) {
  return await invoke<{ pid: number | null, hold: LaunchHold | null }>('launch_work', {
    isRunAsAdmin,
    workLnkId,
    offline,
  })
}

export async function commandListWorkLnks(workId: string) {
  return await invoke<[number, string][]>('list_work_lnks', { workId })
}

export async function commandGetPlayTomeMinutes(workId: string) {
  return await invoke<number>('get_play_time_minutes', { workId })
}

export async function commandDeleteWork(workId: string) {
  return await invoke<void>('delete_work', { workId })
}

// 詳細未登録の EGS ID 群を取得
export async function commandGetNotRegisteredErogamescapeInformationIds() {
  return await invoke<number[]>('get_not_registered_erogamescape_information_ids', {})
}

export async function commandLinkUnmappedDmmTitles() {
  return invoke<number>('link_unmapped_dmm_titles')
}

export interface ErogamescapeInformationInput {
  erogamescapeId: number
  gamenameRuby: string
  brandname: string
  brandnameRuby: string
  sellday: string
  isNukige: boolean
}
export async function commandUpsertErogamescapeInformation(details: ErogamescapeInformationInput[]) {
  return await invoke<void>('upsert_erogamescape_information', { details })
}

// removed: commandGetAllElements

export async function commandSetWorksHidden(workIds: string[], hidden: boolean) {
  return await invoke<string[]>('set_works_hidden', { workIds, hidden })
}

export async function commandUpdateWorkLike(workId: string, isLike: boolean) {
  return await invoke<void>('update_work_like', { workId, isLike })
}

export async function commandOpenFolder(path: string) {
  return await invoke<void>('open_folder', { path })
}

export async function commandGetAllGameCacheLastUpdated() {
  const [id, dateString] = await invoke<[number, string]>(
    'get_all_game_cache_last_updated',
  )
  return { id, date: new Date(dateString) }
}

export async function commandUpdateAllGameCache(gameCaches: AllGameCacheOne[]) {
  await invoke('update_all_game_cache', {
    gameCaches,
  })
}

export async function commandGetInvalidThumbnailCacheIds() {
  return await invoke<number[]>('get_invalid_thumbnail_cache_ids')
}

export async function commandRetryMissingCatalogThumbnails() {
  return await invoke<number>('retry_missing_catalog_thumbnails')
}

export async function commandGetGameCandidates(filepath: string) {
  return await invoke<AllGameCacheOne[]>('get_game_candidates', {
    filepath,
  })
}

export async function commandGetGameCandidatesByName(gameName: string) {
  return await invoke<AllGameCacheOne[]>('get_game_candidates_by_name', { gameName })
}

export async function commandGetExePathByLnk(filepath: string) {
  return await invoke<string>('get_exe_path_by_lnk', {
    filepath,
  })
}

export async function commandGetGameCacheById(id: number) {
  return await invoke<AllGameCacheOne | null>('get_game_cache_by_id', {
    id,
  })
}

export async function commandSaveScreenshotByPid(workId: string, processId: number) {
  return await invoke<string>('save_screenshot_by_pid', {
    workId,
    processId,
  })
}

export async function commandOpenUrl(url: string) {
  return await invoke<void>('open_url', { url })
}

export async function commandShowOsNotification(
  title: string,
  body?: string,
  activationUrl?: string,
) {
  return await invoke<void>('show_os_notification', {
    title,
    body,
    activationUrl,
  })
}

// 拡張機能連携用の新しいコマンド

export async function commandGetSyncStatus() {
  return await invoke<any>('get_sync_status')
}

export async function commandSetExtensionConfig(config: any) {
  return await invoke<void>('set_extension_config', { config })
}

// 拡張機能インストーラー関連の型定義
interface ExtensionManifestInfo {
  name: string
  version: string
  extension_id: string
  description: string
}

interface ExtensionPackageInfo {
  version: string
  package_path: string
  manifest_info: ExtensionManifestInfo
}

export async function commandGenerateExtensionPackage() {
  return await invoke<ExtensionPackageInfo>('generate_extension_package')
}

export async function commandSetupNativeMessagingHost(options?: { extensionId?: string }) {
  return await invoke<string>('setup_native_messaging_host', options || {})
}

export async function commandGetExtensionPackageInfo() {
  return await invoke<ExtensionPackageInfo | null>('get_extension_package_info')
}

export async function commandCopyExtensionForDevelopment() {
  return await invoke<string>('copy_extension_for_development')
}

export async function commandGetDevExtensionInfo() {
  return await invoke<string | null>('get_dev_extension_info')
}

// Native Messaging Host Logs
export interface HostLogItem {
  id: number
  level: number
  typ: number
  message: string
  truncated: boolean
  created_at: string
}
export interface HostLogsResponse {
  items: HostLogItem[]
  total: number
}
export interface HostLogPage {
  limit: number
  offset: number
  level?: number
  typ?: number
}

export async function commandGetNativeHostLogs(page: HostLogPage) {
  return await invoke<HostLogsResponse>('get_native_host_logs', { request: { ...page, preview: true } })
}

export async function commandGetNativeHostLogMessage(logId: number) {
  return await invoke<string | null>('get_native_host_log_message', { logId })
}

export interface RegistryKeyInfo {
  browser: string
  key_path: string
  value: string | null
  exists: boolean
}

export async function commandCheckRegistryKeys() {
  return await invoke<RegistryKeyInfo[]>('check_registry_keys')
}

export async function commandRemoveRegistryKeys() {
  return await invoke<string[]>('remove_registry_keys')
}

// WorkDetails
export interface WorkListItemVm {
  id: string
  title: string
  isHidden?: boolean
  icon?: { path: string }
  thumbnail?: { path: string, width?: number, height?: number }
  dmm?: { storeId: string, parentPack?: { storeId: string, category: string, subcategory: string } | null }
  dlsite?: { storeId: string }
  likeAt?: string | null
  installAt?: string | null
  lastPlayAt?: string | null
  registeredAt?: string | null
  erogamescapeId?: number | null
  gamenameRuby?: string
  brandname?: string
  brandnameRuby?: string
  sellday?: string
  isNukige?: boolean
  hasPath?: boolean
}

interface ImageLocation {
  directory: string
  extension: string
}

// Rust の WorkListItemVm::serialize と同じ順序。空欄は null が届く。
type WorkListRow = [
  id: string,
  title: string,
  isHidden: boolean,
  hasPath: boolean,
  registeredAt: string,
  dmm: WorkListItemVm['dmm'] | null,
  dlsite: WorkListItemVm['dlsite'] | null,
  erogamescapeId: number | null,
  gamenameRuby: string | null,
  brandname: string | null,
  brandnameRuby: string | null,
  sellday: string | null,
  isNukige: boolean | null,
  likeAt: string | null,
  installAt: string | null,
  lastPlayAt: string | null,
  iconLocation: number | null,
  thumbnailLocation: number | null,
  thumbnailWidth: number | null,
  thumbnailHeight: number | null,
]

interface WorkListResponse {
  items: WorkListRow[]
  icons: ImageLocation[]
  thumbnails: ImageLocation[]
}

export async function commandGetWorkList(): Promise<WorkListItemVm[]> {
  const { items, icons, thumbnails } = await invoke<WorkListResponse>('get_work_list')
  return items.map((row) => {
    const [
      id,
      title,
      isHidden,
      hasPath,
      registeredAt,
      dmm,
      dlsite,
      erogamescapeId,
      gamenameRuby,
      brandname,
      brandnameRuby,
      sellday,
      isNukige,
      likeAt,
      installAt,
      lastPlayAt,
      iconLocation,
      thumbnailLocation,
      thumbnailWidth,
      thumbnailHeight,
    ] = row
    const icon = iconLocation == null ? undefined : icons[iconLocation]
    const thumbnail = thumbnailLocation == null ? undefined : thumbnails[thumbnailLocation]
    return {
      id,
      title,
      isHidden,
      hasPath,
      registeredAt,
      dmm: dmm ?? undefined,
      dlsite: dlsite ?? undefined,
      erogamescapeId: erogamescapeId ?? undefined,
      gamenameRuby: gamenameRuby ?? undefined,
      brandname: brandname ?? undefined,
      brandnameRuby: brandnameRuby ?? undefined,
      sellday: sellday ?? undefined,
      isNukige: isNukige ?? undefined,
      likeAt: likeAt ?? undefined,
      installAt: installAt ?? undefined,
      lastPlayAt: lastPlayAt ?? undefined,
      icon: icon && { path: `${icon.directory}${id}.${icon.extension}` },
      thumbnail: thumbnail && {
        path: `${thumbnail.directory}${id}.${thumbnail.extension}`,
        width: thumbnailWidth ?? undefined,
        height: thumbnailHeight ?? undefined,
      },
    }
  })
}

export interface WorkDetailsVm { id: string, isHidden: boolean, title: string, dmm?: { id: number, storeId: string, category: string, subcategory: string, parentPack?: { storeId: string, category: string, subcategory: string } | null }, dlsite?: { id: number, storeId: string, category: string }, erogamescapeId?: number | null, erogamescapeInformation?: { gamenameRuby: string, brandname: string, brandnameRuby: string, sellday: string, isNukige: boolean }, icon?: { path: string } | null, thumbnail?: { path: string, width?: number, height?: number } | null, latestDownloadPath?: { id: number, workId: string, downloadPath: string } | null, originalPath?: string | null, likeAt?: string | null, installAt?: string | null, lastPlayAt?: string | null, registeredAt?: string | null }
export async function commandGetWorkDetailsAll() {
  return await invoke<WorkDetailsVm[]>('get_work_details_all')
}

export async function commandGetWorkDetailsByWorkId(workId: string) {
  return await invoke<WorkDetailsVm | null>('get_work_details_by_work_id', { workId })
}

export async function commandGetWorkOriginalImage(workId: string) {
  return await invoke<string | null>('get_work_original_image', { workId })
}

// Work Paths
export interface WorkLnkVm { id: number, lnkPath: string }
export interface WorkPathsVm { lnks: WorkLnkVm[] }
export async function commandGetWorkPaths(workId: string) {
  return await invoke<WorkPathsVm>('get_work_paths', { workId })
}

// Image Save Queue
export interface ImageSaveQueueRowVm {
  id: number
  src: string
  srcType: number
  dstPath: string
  preprocess: number
  lastError?: string | null
}
export async function commandGetImageSaveQueue(req?: { limit?: number, status?: 'unfinished' | 'finished' }) {
  return await invoke<ImageSaveQueueRowVm[]>('get_image_save_queue', req ? { request: req } : {})
}

// Backfill for missing thumbnail sizes
export async function commandBackfillThumbnailSizes() {
  return await invoke<number>('backfill_thumbnail_sizes')
}

export interface StoragePathSettingsVm {
  imageStorageDir: string | null
  downloadedGameStorageDir: string | null
}

export type GameStore = 'DMM' | 'DLsite'
export interface InstallationJob {
  id: string
  store: GameStore
  storeId: string
  phase: 'downloading' | 'blocked' | 'extracting' | 'failed' | 'ready'
  holdReason?: 'review' | 'scanning' | 'paused' | 'blocked' | null
  completed: number
  expected: number
  receivedBytes: number
  totalBytes: number
  error: string
  updatedAt: number
  connected: boolean
  retryRequested: boolean
}
export interface IntegrationActivity {
  connected: boolean
  downloadDirectory: string
  jobs: InstallationJob[]
  syncs: { store: GameStore, at: string, count: number, error: string }[]
}
export const commandGetIntegrationActivity = () => invoke<IntegrationActivity>('get_integration_activity')
export const commandRetryInstallation = (jobId: string) => invoke<void>('retry_installation', { jobId })

export async function commandGetStorageSettings() {
  return await invoke<StoragePathSettingsVm>('get_storage_settings')
}

export async function commandSetStorageSettings(settings: StoragePathSettingsVm) {
  return await invoke<StoragePathSettingsVm>('set_storage_settings', { settings })
}

// Process pending exe links (work_link_pending_exe)
export async function commandProcessPendingExeLinks() {
  return await invoke<void>('process_pending_exe_links')
}
