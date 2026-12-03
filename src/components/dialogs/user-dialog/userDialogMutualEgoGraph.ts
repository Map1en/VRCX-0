import { assignMutualFriendCommunities } from '@/lib/mutual-friends/mutualFriendsCommunities';
import {
    mutualFriendsCommunityPalette,
    mutualFriendsNeutralCommunityColor
} from '@/lib/mutual-friends/mutualFriendsPalette';
import type {
    MutualFriendCommunityAssignment,
    MutualFriendGraph,
    MutualFriendLink,
    MutualFriendNode
} from '@/lib/mutual-friends/mutualFriendsTypes';

type EgoGraphNode = { id: string; label: string };

const EGO_COMMUNITY_OPTIONS = {
    resolution: 0.6,
    namedLimit: 3,
    minNamedSize: 3
};

export function buildUserMutualEgoGraph({
    friends,
    links,
    nodeById
}: {
    friends: readonly EgoGraphNode[];
    links: readonly MutualFriendLink[];
    nodeById: ReadonlyMap<string, MutualFriendNode>;
}): MutualFriendGraph {
    const friendIds = new Set(friends.map((friend) => friend.id));
    const friendLinks = links.filter(
        (link) => friendIds.has(link.source) && friendIds.has(link.target)
    );
    const degreeById = new Map<string, number>();
    for (const link of friendLinks) {
        degreeById.set(link.source, (degreeById.get(link.source) ?? 0) + 1);
        degreeById.set(link.target, (degreeById.get(link.target) ?? 0) + 1);
    }

    return {
        nodes: friends.map((friend) => {
            const node = nodeById.get(friend.id);
            return {
                id: friend.id,
                label: friend.label,
                lastFetchedAt: node?.lastFetchedAt ?? null,
                optedOut: node?.optedOut ?? false,
                degree: degreeById.get(friend.id) ?? 0,
                mutualCount: node?.mutualCount ?? 0
            };
        }),
        links: friendLinks
    };
}

export function assignUserMutualEgoCommunities(
    egoGraph: MutualFriendGraph,
    isDarkMode: boolean
): MutualFriendCommunityAssignment {
    return assignMutualFriendCommunities(
        egoGraph,
        mutualFriendsCommunityPalette(isDarkMode),
        mutualFriendsNeutralCommunityColor(isDarkMode),
        EGO_COMMUNITY_OPTIONS
    );
}
