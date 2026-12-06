import { useMemo } from 'react';

import { useActivityUserAvatars } from '@/features/activity/useActivityUserAvatars';
import {
    useActivityWorldNames,
    type ActivityWorldSummary
} from '@/features/activity/useActivityWorldNames';
import type { AnnualRecapView } from '@/platform/tauri/bindings';

import { useLocalWorldThumbnails, worldImage } from './AnnualRecapPageKit';
import { useRecapPhotoUrls } from './annualRecapPhotos';

const AVATAR_RESOLUTION = 512;

function recapWorldIds(data: AnnualRecapView): string[] {
    const ids = new Set<string>();
    for (const world of data.worlds.top) {
        ids.add(world.worldId);
    }
    for (const id of data.moments.worldDay?.worlds ?? []) {
        ids.add(id);
    }
    const moments = data.moments;
    for (const place of [
        data.newYear?.world,
        data.firstPhoto?.world,
        data.people.firstMet?.world,
        moments.longestStay?.world,
        moments.lateNight?.world,
        moments.duoDay?.world,
        moments.friendBurst?.metWorld,
        ...moments.gatherings.map((gathering) => gathering.world),
        moments.photoWorld?.world,
        moments.discovery?.world,
        moments.comeback?.world,
        moments.companionDay?.world,
        moments.worldReturn?.world,
        moments.reunion?.world,
        data.worlds.shift?.early,
        data.worlds.shift?.late
    ]) {
        if (place?.worldId) {
            ids.add(place.worldId);
        }
    }
    return [...ids];
}

function recapUserIds(data: AnnualRecapView): string[] {
    const ids = new Set<string>();
    for (const person of [
        ...data.people.companions,
        ...data.people.frequent,
        ...data.people.newFriendPeople,
        ...data.people.regulars,
        ...(data.moments.friendBurst?.people ?? []),
        ...(data.moments.duoDay ? [data.moments.duoDay.person] : []),
        ...(data.moments.reunion ? [data.moments.reunion] : [])
    ]) {
        ids.add(person.userId);
    }
    return [...ids];
}

type RecapAssets = {
    worlds: Map<string, ActivityWorldSummary>;
    avatarOf: (userId: string) => string;
    photoUrls: ReadonlyMap<string, string>;
    wallThumbnails: Map<string, string> | null;
    imageUrls: string[];
    sourcesKnown: boolean;
    photosKnown: boolean;
};

export function useRecapAssets(data: AnnualRecapView): RecapAssets {
    const worldIds = useMemo(() => recapWorldIds(data), [data]);
    const worlds = useActivityWorldNames(worldIds);
    const userIds = useMemo(() => recapUserIds(data), [data]);
    const avatarOf = useActivityUserAvatars(userIds, AVATAR_RESOLUTION);
    const reelPaths = useMemo(
        () =>
            [...data.photoReel, ...(data.photoMonths?.photos ?? [])].map(
                (photo) => photo.path
            ),
        [data.photoMonths, data.photoReel]
    );
    const photoUrls = useRecapPhotoUrls(reelPaths);
    const wallThumbnails = useLocalWorldThumbnails(data.worlds.wall);
    const avatarUrls = userIds.map(avatarOf).join('\n');
    const imageUrls = useMemo(
        () => [
            ...[...worlds.keys()].map((id) => worldImage(worlds, id)),
            ...avatarUrls.split('\n'),
            ...photoUrls.values(),
            ...(wallThumbnails?.values() ?? [])
        ],
        [avatarUrls, photoUrls, wallThumbnails, worlds]
    );
    const sourcesKnown =
        wallThumbnails !== null && worldIds.every((id) => worlds.has(id));
    const photosKnown = reelPaths.every((path) => photoUrls.has(path));
    return {
        worlds,
        avatarOf,
        photoUrls,
        wallThumbnails,
        imageUrls,
        sourcesKnown,
        photosKnown
    };
}
