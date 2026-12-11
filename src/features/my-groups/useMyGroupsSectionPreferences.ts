import { useEffect, useState } from 'react';

import configRepository from '@/repositories/configRepository';

export type MyGroupsGroupBy = 'ownership' | 'visibility';

export type MyGroupsSectionKey =
    | 'own'
    | 'joined'
    | 'visible'
    | 'friends'
    | 'hidden'
    | 'pending'
    | 'blocked';

const GROUP_BY_KEY = 'VRCX_MyGroupsGroupBy';

const sectionToggleKeys: Record<MyGroupsSectionKey, string> = {
    own: 'VRCX_MyGroupsOwnSectionOpen',
    joined: 'VRCX_MyGroupsJoinedSectionOpen',
    visible: 'VRCX_MyGroupsVisibleSectionOpen',
    friends: 'VRCX_MyGroupsFriendsSectionOpen',
    hidden: 'VRCX_MyGroupsHiddenSectionOpen',
    pending: 'VRCX_MyGroupsPendingSectionOpen',
    blocked: 'VRCX_MyGroupsBlockedSectionOpen'
};

const sectionDefaults: Record<MyGroupsSectionKey, boolean> = {
    own: true,
    joined: true,
    visible: true,
    friends: true,
    hidden: true,
    pending: true,
    blocked: false
};

const sectionKeys = Object.keys(sectionDefaults) as MyGroupsSectionKey[];

export function useMyGroupsSectionPreferences() {
    const [openSections, setOpenSections] =
        useState<Record<MyGroupsSectionKey, boolean>>(sectionDefaults);
    const [groupBy, setGroupByValue] = useState<MyGroupsGroupBy>('ownership');

    useEffect(() => {
        let active = true;
        Promise.all([
            configRepository.getString(GROUP_BY_KEY, 'ownership'),
            Promise.all(
                sectionKeys.map((key) =>
                    configRepository.getBool(
                        sectionToggleKeys[key],
                        sectionDefaults[key]
                    )
                )
            )
        ])
            .then(([storedGroupBy, openValues]) => {
                if (!active) {
                    return;
                }
                setGroupByValue(
                    storedGroupBy === 'visibility' ? 'visibility' : 'ownership'
                );
                setOpenSections(
                    Object.fromEntries(
                        sectionKeys.map((key, index) => [
                            key,
                            openValues[index]
                        ])
                    ) as Record<MyGroupsSectionKey, boolean>
                );
            })
            .catch(() => {});
        return () => {
            active = false;
        };
    }, []);

    function toggleSection(key: MyGroupsSectionKey) {
        const nextOpen = !openSections[key];
        setOpenSections((current) => ({ ...current, [key]: nextOpen }));
        void configRepository.setBool(sectionToggleKeys[key], nextOpen);
    }

    function setGroupBy(nextGroupBy: MyGroupsGroupBy) {
        setGroupByValue(nextGroupBy);
        void configRepository.setString(GROUP_BY_KEY, nextGroupBy);
    }

    return { groupBy, openSections, setGroupBy, toggleSection };
}
