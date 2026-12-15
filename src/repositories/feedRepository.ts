import type { FeedReadModelResult } from '@/domain/feed/readModel';
import type { FeedFilter, FeedRowOutput } from '@/platform/tauri/bindings';

import configRepository from './configRepository';
import feedPersistenceRepository from './feedPersistenceRepository';
import type { FeedCursor } from './feedPersistenceRepository';
import userSessionRepository from './userSessionRepository';

export const FEED_FILTER_TYPES: readonly FeedFilter[] = Object.freeze([
    'GPS',
    'Online',
    'Offline',
    'Status',
    'Avatar',
    'Bio'
]);

export type FeedFilterType = FeedFilter;

export function isFeedFilterType(value: unknown): value is FeedFilterType {
    return FEED_FILTER_TYPES.some((filter) => filter === value);
}

interface FeedQueryOptions {
    userId: string;
    search?: string;
    filters?: FeedFilter[];
    favoriteUserIds?: string[];
    scopedUserIds?: readonly string[];
    excludedFavoriteUserIds?: string[];
    locationHiddenUserIds?: string[];
    dateFrom?: string;
    dateTo?: string;
    maxEntries?: number;
    cursor?: FeedCursor | null;
    favoritesOnly?: boolean;
}

interface FeedLatestQueryOptions {
    userId: string;
    filters?: FeedFilter[];
    favoriteUserIds?: string[];
    scopedUserIds?: readonly string[];
    excludedFavoriteUserIds?: string[];
    locationHiddenUserIds?: string[];
    favoritesOnly?: boolean;
    maxRows?: number;
}

interface FeedSearchQueryOptions extends FeedLatestQueryOptions {
    search?: string;
    dateFrom?: string;
    dateTo?: string;
}

interface FeedReadyState {
    normalizedUserId: string;
    maxTableSize: number;
}

function normalizeUserId(value: string): string {
    return value.trim();
}

function normalizeUserIdList(value: readonly string[] = []): string[] {
    return Array.from(
        new Set(value.map((entry) => normalizeUserId(entry)).filter(Boolean))
    );
}

function normalizeFilterList(filters: FeedFilter[] = []): FeedFilterType[] {
    return Array.from(new Set(filters));
}

class FeedRepository {
    #currentUserId: string = '';

    async #ensureReady(userId: string): Promise<FeedReadyState> {
        const normalizedUserId = normalizeUserId(userId);
        if (!normalizedUserId) {
            throw new Error('FeedRepository requires a current user id.');
        }

        const maxTableSize = await configRepository.getInt(
            'maxTableSize_v2',
            500
        );

        if (this.#currentUserId !== normalizedUserId) {
            await userSessionRepository.ensureUserTables(normalizedUserId);
            this.#currentUserId = normalizedUserId;
        }

        return {
            normalizedUserId,
            maxTableSize
        };
    }

    async queryFeed({
        userId,
        search = '',
        filters = [],
        favoriteUserIds = [],
        scopedUserIds = [],
        excludedFavoriteUserIds = [],
        locationHiddenUserIds = [],
        dateFrom = '',
        dateTo = '',
        maxEntries,
        cursor = null,
        favoritesOnly = false
    }: FeedQueryOptions): Promise<FeedRowOutput[]> {
        const { normalizedUserId, maxTableSize } =
            await this.#ensureReady(userId);
        const normalizedFilters = normalizeFilterList(filters);
        const normalizedFavorites = normalizeUserIdList(favoriteUserIds);
        const normalizedScoped = normalizeUserIdList(scopedUserIds);
        const normalizedExcludedFavorites = normalizeUserIdList(
            excludedFavoriteUserIds
        );
        const normalizedSearch = search.trim();

        if (normalizedSearch || dateFrom || dateTo) {
            return feedPersistenceRepository.searchFeedPage({
                userId: normalizedUserId,
                search: normalizedSearch,
                filters: normalizedFilters,
                vipList: favoritesOnly ? normalizedFavorites : [],
                scopedUserIds: normalizedScoped,
                excludedUserIds: normalizedExcludedFavorites,
                locationHiddenUserIds: normalizeUserIdList(
                    locationHiddenUserIds
                ),
                maxEntries: maxEntries ?? maxTableSize,
                dateFrom,
                dateTo,
                cursor
            });
        }

        return feedPersistenceRepository.lookupFeedDatabase(
            normalizedUserId,
            normalizedFilters,
            normalizedFavorites,
            maxEntries ?? maxTableSize,
            cursor,
            normalizedExcludedFavorites,
            normalizedScoped,
            normalizeUserIdList(locationHiddenUserIds)
        );
    }

    async queryFeedPage(options: FeedQueryOptions): Promise<FeedRowOutput[]> {
        return this.queryFeed(options);
    }

    async queryFeedSearch({
        search = '',
        dateFrom = '',
        dateTo = '',
        maxRows,
        ...options
    }: FeedSearchQueryOptions): Promise<FeedReadModelResult<FeedRowOutput>> {
        const resolvedMaxRows =
            maxRows ?? (await configRepository.getInt('searchLimit', 50000));
        const normalizedSearch = search.trim();
        if (!normalizedSearch && !dateFrom && !dateTo) {
            return this.queryFeedLatest({
                ...options,
                maxRows: resolvedMaxRows
            });
        }
        const { normalizedUserId } = await this.#ensureReady(options.userId);
        return feedPersistenceRepository.searchFeedDatabase(
            normalizedSearch,
            normalizeFilterList(options.filters),
            normalizeUserIdList(options.favoriteUserIds),
            resolvedMaxRows,
            dateFrom,
            dateTo,
            normalizedUserId,
            normalizeUserIdList(options.excludedFavoriteUserIds),
            normalizeUserIdList(options.scopedUserIds),
            options.favoritesOnly,
            normalizeUserIdList(options.locationHiddenUserIds)
        );
    }

    async queryFeedLatest({
        userId,
        filters = [],
        favoriteUserIds = [],
        scopedUserIds = [],
        excludedFavoriteUserIds = [],
        locationHiddenUserIds = [],
        favoritesOnly = false,
        maxRows
    }: FeedLatestQueryOptions): Promise<FeedReadModelResult<FeedRowOutput>> {
        const { normalizedUserId, maxTableSize } =
            await this.#ensureReady(userId);
        const normalizedFilters = normalizeFilterList(filters);
        const normalizedFavorites = normalizeUserIdList(favoriteUserIds);
        const normalizedScoped = normalizeUserIdList(scopedUserIds);
        const normalizedExcludedFavorites = normalizeUserIdList(
            excludedFavoriteUserIds
        );

        return feedPersistenceRepository.queryFeedLatest({
            userId: normalizedUserId,
            filters: normalizedFilters,
            favoriteUserIds: normalizedFavorites,
            scopedUserIds: normalizedScoped,
            excludedUserIds: normalizedExcludedFavorites,
            locationHiddenUserIds: normalizeUserIdList(locationHiddenUserIds),
            favoritesOnly,
            maxRows: maxRows ?? maxTableSize
        });
    }
}

const feedRepository = new FeedRepository();

export default feedRepository;
