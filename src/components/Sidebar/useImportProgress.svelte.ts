import type {
  ImageQueueWorkerStatusPayload,
  ScanCandidateDiscoveredPayload,
  ScanExploreFinishedPayload,
} from '../../lib/event/types'
import { useEvent } from '../../lib/event'

export type ScanTaskStatus = 'idle' | 'running' | 'done'

export interface ScanProgressState {
  startedAt: number | null
  elapsedSeconds: number
  explore: {
    status: ScanTaskStatus
    discoveredCandidates: number
    visitedFolders: number
    currentPath: string | null
    totalCandidates: number | null
  }
  judge: {
    status: ScanTaskStatus
    judgedCount: number
    recognizedCount: number
    totalCandidates: number | null
  }
  registration: {
    status: ScanTaskStatus
    saving: boolean
    processed: number
    total: number
  }
  images: {
    status: ScanTaskStatus
    processedCount: number
    totalCount: number | null
  }
}

function createInitialState(): ScanProgressState {
  return {
    startedAt: null,
    elapsedSeconds: 0,
    explore: {
      status: 'idle',
      discoveredCandidates: 0,
      visitedFolders: 0,
      currentPath: null,
      totalCandidates: null,
    },
    judge: {
      status: 'idle',
      judgedCount: 0,
      recognizedCount: 0,
      totalCandidates: null,
    },
    registration: {
      status: 'idle',
      saving: false,
      processed: 0,
      total: 0,
    },
    images: {
      status: 'idle',
      processedCount: 0,
      totalCount: null,
    },
  }
}

export function useImportProgress() {
  let progress = $state<ScanProgressState>(createInitialState())
  let isListening = $state(false)
  let timerId: ReturnType<typeof setInterval> | null = null

  const event = useEvent()

  const syncElapsed = () => {
    if (progress.startedAt === null) {
      progress.elapsedSeconds = 0
      return
    }

    progress.elapsedSeconds = Math.max(
      0,
      Math.floor((Date.now() - progress.startedAt) / 1000),
    )
  }

  const stopElapsedTimer = () => {
    if (timerId !== null) {
      clearInterval(timerId)
      timerId = null
    }
  }

  const startElapsedTimer = () => {
    stopElapsedTimer()
    syncElapsed()
    timerId = setInterval(syncElapsed, 1000)
  }

  const resetProgress = () => {
    stopElapsedTimer()
    progress = createInitialState()
  }

  const beginScan = () => {
    resetProgress()
    progress.startedAt = Date.now()
    progress.explore.status = 'running'
    progress.judge.status = 'running'
    progress.images.status = 'idle'
    startElapsedTimer()
  }

  const finishScan = () => {
    syncElapsed()
    stopElapsedTimer()
  }

  const completeJudgeIfReady = () => {
    if (
      progress.explore.status === 'done'
      && progress.judge.totalCandidates !== null
      && progress.judge.judgedCount >= progress.judge.totalCandidates
    ) {
      progress.judge.status = 'done'
    }
  }

  const completeImagesIfReady = () => {
    if (
      progress.images.status === 'running'
      && progress.images.totalCount !== null
      && progress.images.processedCount >= progress.images.totalCount
    ) {
      // ワーカー完了イベントを待つが、件数が揃っているなら完了扱いでもよい
      progress.images.status = 'done'
    }
  }

  const startListening = async () => {
    if (isListening) {
      return
    }

    // 各イベントの登録は独立している。進捗表示の失敗で作品の取り込みまで止めない。
    const registrations = await Promise.allSettled([
      event.startListen('scanProgress', ({ phase, processed, total, message }) => {
        switch (phase) {
          case 'explore':
            progress.explore.visitedFolders = processed
            progress.explore.currentPath = message ?? null
            break
          case 'checking':
          case 'saving':
            progress.registration = { status: 'running', saving: phase === 'saving', processed, total }
            break
          case 'registered':
            progress.registration = { status: 'done', saving: false, processed, total }
            progress.images.status = 'running'
            break
        }
      }),
      event.startListen('scanCandidateDiscovered', (payload: ScanCandidateDiscoveredPayload) => {
        progress.explore.status = 'running'
        progress.explore.discoveredCandidates = payload.count
        progress.explore.currentPath = payload.path
      }),
      event.startListen('scanExploreFinished', (payload: ScanExploreFinishedPayload) => {
        progress.explore.status = 'done'
        progress.explore.discoveredCandidates = payload.totalCandidates
        progress.explore.totalCandidates = payload.totalCandidates
        progress.judge.totalCandidates = payload.totalCandidates
        completeJudgeIfReady()
      }),
      event.startListen('scanJudgeProgress', (payload) => {
        progress.judge.judgedCount = payload.judgedCount
        progress.judge.recognizedCount = payload.recognizedCount
        completeJudgeIfReady()
      }),
      event.startListen('imageQueueWorkerStarted', (payload: ImageQueueWorkerStatusPayload) => {
        progress.images.status = 'running'
        progress.images.processedCount = payload.processedCount
        progress.images.totalCount = payload.totalCount ?? null
      }),
      event.startListen('imageQueueProgress', (processedCount) => {
        progress.images.processedCount = processedCount
        completeImagesIfReady()
      }),
      event.startListen('imageQueueWorkerFinished', (payload: ImageQueueWorkerStatusPayload) => {
        progress.images.status = 'done'
        progress.images.processedCount = payload.processedCount
        progress.images.totalCount = payload.totalCount ?? progress.images.totalCount
      }),
    ])
    for (const registration of registrations) {
      if (registration.status === 'rejected')
        console.warn('取り込みの進捗を購読できませんでした', registration.reason)
    }

    isListening = true
  }

  const stopListening = () => {
    // 途中の購読で失敗したときにも、開始済みのリスナーを残さない。
    stopElapsedTimer()
    event.stopAll()
    isListening = false
  }

  return {
    progress: () => progress,
    isListening: () => isListening,
    startListening,
    stopListening,
    resetProgress,
    beginScan,
    finishScan,
  }
}
