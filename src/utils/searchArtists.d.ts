export interface SearchArtistInput {
  artist?: string | null
  thumbnail_url?: string | null
}

export interface SearchArtistItem {
  name: string
  thumbnail_url: string
}

export declare function isValidArtistName(rawName: string | null | undefined): boolean

export declare function extractSearchArtists(
  tracks: readonly SearchArtistInput[],
  maxCount?: number
): SearchArtistItem[]
