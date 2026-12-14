import { beforeEach, describe, expect, it } from 'vitest';

import type { AuthenticatedRuntimePhaseSnapshot } from '@/platform/tauri/bindings';
import { useFavoriteStore } from '@/state/favoriteStore';
import { useFriendRosterStore } from '@/state/friendRosterStore';
import { useRuntimeStore } from '@/state/runtimeStore';
import { useSessionStore } from '@/state/sessionStore';

import {
    applyAuthenticatedRuntimePhaseSnapshot,
    handleAuthenticatedRuntimeRealtimeStatus,
    replayDeferredAuthenticatedRuntimePhaseSnapshots,
    resetAuthenticatedRuntimeMirror
} from './authenticatedRuntimeService';

function phaseSnapshot(
    patch: Partial<AuthenticatedRuntimePhaseSnapshot> = {}
): AuthenticatedRuntimePhaseSnapshot {
    return {
        runId: 7,
        authScopeGeneration: 3,
        userId: 'usr_self',
        endpoint: 'https://api.example.test/api/1',
        websocket: 'wss://pipeline.example.test',
        phase: 'ready',
        friends: {
            status: 'ready',
            attempt: 1,
            retryDelaySeconds: null,
            detail: 'Friends ready.',
            lastError: null
        },
        favorites: {
            status: 'ready',
            attempt: 1,
            retryDelaySeconds: null,
            detail: 'Favorites ready.',
            lastError: null
        },
        realtime: {
            status: 'ready',
            attempt: 1,
            retryDelaySeconds: null,
            detail: 'Realtime ready.',
            lastError: null
        },
        realtimeHealth: {
            interrupted: false,
            disconnectedAt: null,
            retryAt: null
        },
        friendBaselineRevision: 1,
        friendBaseline: {
            userId: 'usr_self',
            stale: false,
            count: 1,
            detail: 'Friends ready.',
            snapshot: {
                friendsById: {
                    usr_friend: {
                        id: 'usr_friend',
                        displayName: 'Friend',
                        state: 'online'
                    }
                },
                presenceById: {},
                currentUserId: 'usr_self',
                generation: 1
            },
            friendLogChanged: false
        },
        favoritesBaseline: {
            userId: 'usr_self',
            stale: false,
            count: 1,
            snapshot: {
                currentUserId: 'usr_self',
                favoriteLimits: {},
                remoteFavoritesById: {},
                favoritesSortOrder: [],
                favoriteFriendIds: ['usr_friend'],
                groupedFavoriteFriendIdsByGroupKey: {},
                favoriteWorldIds: [],
                groupedFavoriteWorldIdsByGroupKey: {},
                favoriteAvatarIds: [],
                cachedFavoriteGroupsById: {},
                favoriteFriendGroups: [],
                favoriteWorldGroups: [],
                favoriteAvatarGroups: [],
                localAvatarFavorites: {},
                localFriendFavorites: {
                    1: ['usr_friend']
                },
                localAvatarFavoriteGroups: [],
                localFriendFavoriteGroups: [
                    { id: 1, kind: 'friend', name: 'Favorites', shared: false }
                ],
                localAvatarFavoritesList: [],
                localFriendFavoritesList: ['usr_friend'],
                detail: 'Favorites ready.'
            }
        },
        realtimeTransport: {
            generation: 11,
            clientRunId: 7,
            sessionGeneration: 4
        },
        updatedAt: '2026-07-17T00:00:00.000Z',
        ...patch
    };
}

describe('authenticatedRuntimeService', () => {
    beforeEach(() => {
        resetAuthenticatedRuntimeMirror();
        useRuntimeStore.getState().resetRuntimeState();
        useSessionStore.getState().resetSessionState();
        useFriendRosterStore.getState().resetRoster();
        useFavoriteStore.getState().resetFavorites();
        useRuntimeStore.getState().setAuthBootstrap({
            currentUserId: 'usr_self',
            currentUserEndpoint: 'https://api.example.test/api/1',
            currentUserWebsocket: 'wss://pipeline.example.test',
            currentUserSnapshot: {
                id: 'usr_self',
                displayName: 'Self'
            }
        });
        useRuntimeStore.getState().setAuthenticatedSessionProjection({
            revision: 1,
            session: {
                authScopeGeneration: 3,
                userId: 'usr_self',
                displayName: 'Self',
                endpoint: 'https://api.example.test/api/1',
                websocket: 'wss://pipeline.example.test',
                currentUserSnapshot: {
                    id: 'usr_self',
                    displayName: 'Self'
                }
            }
        });
        useSessionStore.getState().setSessionState({
            isLoggedIn: true,
            sessionPhase: 'ready'
        });
    });

    it('hydrates friend, favorite, and connected transport mirrors from a ready phase', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        expect(useSessionStore.getState()).toMatchObject({
            isFriendsLoaded: true,
            isFavoritesLoaded: true,
            transportStatus: 'pipeline-connected'
        });
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            true
        );
        expect(
            useFriendRosterStore.getState().friendsById.usr_friend?.displayName
        ).toBe('Friend');
        expect(useFavoriteStore.getState().currentUserId).toBe('usr_self');
    });

    it('applies a newer friend baseline revision within the same runtime run', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                friendBaselineRevision: 2,
                friendBaseline: {
                    userId: 'usr_self',
                    stale: false,
                    count: 1,
                    detail: 'Friends reloaded.',
                    snapshot: {
                        friendsById: {
                            usr_reloaded: {
                                id: 'usr_reloaded',
                                displayName: 'Reloaded Friend',
                                state: 'online'
                            }
                        },
                        presenceById: {},
                        currentUserId: 'usr_self',
                        generation: 1
                    },
                    friendLogChanged: false
                }
            })
        );

        expect(
            Object.keys(useFriendRosterStore.getState().friendsById)
        ).toEqual(['usr_reloaded']);
        expect(
            useFriendRosterStore.getState().friendsById.usr_reloaded
                ?.displayName
        ).toBe('Reloaded Friend');

        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        expect(
            Object.keys(useFriendRosterStore.getState().friendsById)
        ).toEqual(['usr_reloaded']);
    });

    it('applies the current friend baseline after a newer step-only snapshot', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                friendBaseline: null,
                updatedAt: '2026-07-17T00:00:05.000Z'
            })
        );
        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);

        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        expect(useSessionStore.getState().isFriendsLoaded).toBe(true);
        expect(
            Object.keys(useFriendRosterStore.getState().friendsById)
        ).toEqual(['usr_friend']);
    });

    it('does not apply an older friend baseline revision out of order', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ friendBaselineRevision: 2, friendBaseline: null })
        );

        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);
        expect(useFriendRosterStore.getState().friendsById).toEqual({});
    });

    it('replays a friend baseline that arrived before the session was ready', () => {
        useSessionStore.getState().setSessionState({
            isLoggedIn: false,
            sessionPhase: 'bootstrapping'
        });
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                friendBaseline: null,
                updatedAt: '2026-07-17T00:00:05.000Z'
            })
        );
        replayDeferredAuthenticatedRuntimePhaseSnapshots();
        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);

        useSessionStore.getState().setSessionState({
            isLoggedIn: true,
            sessionPhase: 'ready'
        });
        replayDeferredAuthenticatedRuntimePhaseSnapshots();

        expect(useSessionStore.getState().isFriendsLoaded).toBe(true);
        expect(
            Object.keys(useFriendRosterStore.getState().friendsById)
        ).toEqual(['usr_friend']);
    });

    it('drops a deferred friend baseline superseded by a newer run', () => {
        useSessionStore.getState().setSessionState({
            isLoggedIn: false,
            sessionPhase: 'bootstrapping'
        });
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                runId: 8,
                phase: 'starting',
                friends: {
                    status: 'running',
                    attempt: 1,
                    retryDelaySeconds: null,
                    detail: 'Friends loading.',
                    lastError: null
                },
                friendBaseline: null
            })
        );

        useSessionStore.getState().setSessionState({
            isLoggedIn: true,
            sessionPhase: 'ready'
        });
        replayDeferredAuthenticatedRuntimePhaseSnapshots();

        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);
        expect(useFriendRosterStore.getState().friendsById).toEqual({});
    });

    it('keeps a deferred snapshot for another session deferred after ready', () => {
        useSessionStore.getState().setSessionState({
            isLoggedIn: false,
            sessionPhase: 'bootstrapping'
        });
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ authScopeGeneration: 2 })
        );

        useSessionStore.getState().setSessionState({
            isLoggedIn: true,
            sessionPhase: 'ready'
        });
        replayDeferredAuthenticatedRuntimePhaseSnapshots();
        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);

        useRuntimeStore.getState().setAuthenticatedSessionProjection({
            revision: 2,
            session: {
                authScopeGeneration: 2,
                userId: 'usr_self',
                displayName: 'Self',
                endpoint: 'https://api.example.test/api/1',
                websocket: 'wss://pipeline.example.test',
                currentUserSnapshot: {
                    id: 'usr_self',
                    displayName: 'Self'
                }
            }
        });
        replayDeferredAuthenticatedRuntimePhaseSnapshots();
        expect(useSessionStore.getState().isFriendsLoaded).toBe(true);
    });

    it('ignores a phase snapshot for another authenticated user', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ userId: 'usr_other' })
        );

        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);
        expect(useSessionStore.getState().isFavoritesLoaded).toBe(false);
    });

    it('ignores a phase snapshot from an older authenticated scope', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ authScopeGeneration: 2 })
        );

        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);
        expect(useSessionStore.getState().isFavoritesLoaded).toBe(false);
    });

    it('does not let another user snapshot block the current session', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ runId: 8, userId: 'usr_other' })
        );
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        expect(useSessionStore.getState().isFriendsLoaded).toBe(true);
        expect(useSessionStore.getState().isFavoritesLoaded).toBe(true);
    });

    it('ignores a phase snapshot for another websocket owner', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({ websocket: 'wss://other.example.test' })
        );

        expect(useSessionStore.getState().isFriendsLoaded).toBe(false);
        expect(useSessionStore.getState().isFavoritesLoaded).toBe(false);
    });

    it('replays an early realtime status after the transport phase arrives', () => {
        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'starting',
                realtime: {
                    status: 'running',
                    attempt: 1,
                    retryDelaySeconds: null,
                    detail: 'Realtime is starting.',
                    lastError: null
                },
                realtimeTransport: null
            })
        );
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'connected',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: null,
            statusCode: null
        });

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connecting'
        );

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'starting',
                realtime: {
                    status: 'running',
                    attempt: 1,
                    retryDelaySeconds: null,
                    detail: 'Realtime is starting.',
                    lastError: null
                }
            })
        );

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connected'
        );
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            true
        );
    });

    it('accepts realtime status only for the active transport generation', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'error',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.000Z',
            clientRunId: 7,
            generation: 10,
            sessionGeneration: 4,
            reason: 'stale generation',
            statusCode: null
        });
        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connected'
        );

        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'error',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.500Z',
            clientRunId: 8,
            generation: 11,
            sessionGeneration: 4,
            reason: 'other client run',
            statusCode: null
        });
        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connected'
        );

        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'disconnected',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.750Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 5,
            reason: null,
            statusCode: null
        });
        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connected'
        );
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            true
        );

        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'error',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:02.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: 'connection lost',
            statusCode: null
        });
        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-error'
        );
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            false
        );
    });

    it('buffers a future transport generation until its same-run snapshot arrives', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'error',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: 'connection lost',
            statusCode: null
        });
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'connected',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:02.000Z',
            clientRunId: 7,
            generation: 12,
            sessionGeneration: 5,
            reason: null,
            statusCode: null
        });

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-error'
        );

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'starting',
                realtime: {
                    status: 'running',
                    attempt: 2,
                    retryDelaySeconds: null,
                    detail: 'Realtime is starting.',
                    lastError: null
                },
                realtimeTransport: {
                    generation: 12,
                    clientRunId: 7,
                    sessionGeneration: 5
                },
                updatedAt: '2026-07-17T00:00:03.000Z'
            })
        );

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connected'
        );
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            true
        );
    });

    it('shows a new same-run transport attempt as connecting', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'error',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:01.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: 'connection lost',
            statusCode: null
        });

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'starting',
                realtime: {
                    status: 'running',
                    attempt: 2,
                    retryDelaySeconds: null,
                    detail: 'Realtime is starting.',
                    lastError: null
                },
                realtimeTransport: null,
                updatedAt: '2026-07-17T00:00:02.000Z'
            })
        );

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-connecting'
        );
    });

    it('clears the transport mirror when the runtime stops', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'connected',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:02.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: null,
            statusCode: null
        });

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                runId: 8,
                phase: 'stopped',
                realtimeTransport: null
            })
        );

        expect(useSessionStore.getState().transportStatus).toBe('disconnected');
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            false
        );
    });

    it('keeps a terminal realtime failure visible after the transport is cleared', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());
        handleAuthenticatedRuntimeRealtimeStatus({
            status: 'connected',
            websocketDomain: 'wss://pipeline.example.test',
            at: '2026-07-17T00:00:02.000Z',
            clientRunId: 7,
            generation: 11,
            sessionGeneration: 4,
            reason: null,
            statusCode: null
        });

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'error',
                realtime: {
                    status: 'failed',
                    attempt: 1,
                    retryDelaySeconds: null,
                    detail: 'Realtime transport terminated.',
                    lastError: 'Forbidden (status 403)'
                },
                realtimeTransport: null
            })
        );

        expect(useSessionStore.getState().transportStatus).toBe(
            'pipeline-error'
        );
        expect(useRuntimeStore.getState().transport.websocketConnected).toBe(
            false
        );
    });

    it('mirrors the reconnect countdown and reason while no transport is active', () => {
        applyAuthenticatedRuntimePhaseSnapshot(phaseSnapshot());

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                updatedAt: '2026-07-17T00:01:00.000Z',
                realtime: {
                    status: 'retryWaiting',
                    attempt: 2,
                    retryDelaySeconds: 15,
                    detail: 'Realtime transport retry is waiting.',
                    lastError: 'websocket read: connection reset'
                },
                realtimeHealth: {
                    interrupted: true,
                    disconnectedAt: '2026-07-17T00:00:40.000Z',
                    retryAt: '2026-07-17T00:01:15.000Z'
                },
                realtimeTransport: null
            })
        );

        expect(useRuntimeStore.getState().transport).toMatchObject({
            interrupted: true,
            retryWaiting: true,
            retryAt: '2026-07-17T00:01:15.000Z',
            retryAttempt: 2,
            lastError: 'websocket read: connection reset',
            outageStartedAt: '2026-07-17T00:00:40.000Z',
            lastConnectedAt: '2026-07-17T00:00:00.000Z'
        });

        applyAuthenticatedRuntimePhaseSnapshot(
            phaseSnapshot({
                phase: 'stopped',
                updatedAt: '2026-07-17T00:02:00.000Z',
                realtimeTransport: null
            })
        );

        expect(useRuntimeStore.getState().transport).toMatchObject({
            interrupted: false,
            retryWaiting: false,
            retryAt: null,
            lastError: null,
            outageStartedAt: null
        });
    });
});
