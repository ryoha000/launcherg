export const queryKeys = {
  tablet: {
    all: () => ['tablet'] as const,
    status: (work?: string) => ['tablet', 'status', work ?? ''] as const,
  },
  ratings: (username: string) => ['ratings', username] as const,
  recommendationCatalog: () => ['recommendationCatalog'] as const,
  catalogCover: (id: number) => ['catalogCover', id] as const,
  playRecording: { all: () => ['playRecording'] as const },
  playRecords: {
    all: () => ['playRecords'] as const,
    byId: (id: string) => ['playRecords', id] as const,
  },
  gameCandidates: {
    byPath: (path: string) => ['gameCandidates', 'path', path] as const,
    search: (term: string | number | null) => ['gameCandidates', 'search', term] as const,
  },
  integrationActivity: { all: () => ['integrationActivity'] as const },
  workList: { all: () => ['workList'] as const },
  workDetails: {
    all: () => ['workDetails'] as const,
    byId: (id: string) => ['workDetails', id] as const,
    information: (id: number) => ['workInformation', id] as const,
    originalImage: (id: string) => ['workDetails', id, 'originalImage'] as const,
  },
  workLnk: {
    all: () => ['workLnk'] as const,
    byId: (id: string) => ['workLnk', id] as const,
  },
  hostLogs: {
    page: (limit: number, offset: number, level?: number, typ?: number) => ['hostLogs', 'page', limit, offset, level, typ] as const,
    message: (id: number) => ['hostLogs', 'message', id] as const,
  },
  imageQueue: {
    unfinished: () => ['imageQueue', 'unfinished'] as const,
    finished: () => ['imageQueue', 'finished'] as const,
  },
  storagePaths: {
    all: () => ['storagePaths'] as const,
  },
}
