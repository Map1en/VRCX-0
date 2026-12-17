import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LogReader } from './pkg/vrchat_output_log.js';

const WORLD = 'wrld_00000000-0000-4000-8000-000000000001';
const USER = 'usr_00000000-0000-4000-8000-000000000001';

test('reads header lines into events and instance transitions', () => {
    const reader = new LogReader();
    reader.read(
        '2026.01.02 03:04:05 Debug      -  [Behaviour] Entering Room: Example World'
    );
    const joined = reader.read(
        `2026.01.02 03:04:06 Debug      -  [Behaviour] Joining ${WORLD}:1`
    );
    assert.deepEqual(joined.line, {
        time: '2026-01-02T03:04:06',
        level: 'Debug',
        tag: 'Behaviour',
        message: `Joining ${WORLD}:1`,
        content: `[Behaviour] Joining ${WORLD}:1`
    });
    assert.deepEqual(joined.event, {
        type: 'InstanceJoining',
        location: `${WORLD}:1`
    });
    assert.deepEqual(joined.transition, {
        type: 'Joined',
        location: `${WORLD}:1`,
        worldName: 'Example World'
    });

    const player = reader.read(
        `2026.01.02 03:04:07 Debug      -  [Behaviour] OnPlayerJoined Example (${USER})`
    );
    assert.deepEqual(player.event, {
        type: 'PlayerJoined',
        displayName: 'Example',
        userId: USER
    });
    assert.equal(player.transition, undefined);
});

test('reads continuation lines without a header', () => {
    const entry = new LogReader().read(
        ' ---> VRC.Udon.VM.UdonVMException: An exception occurred\r'
    );
    assert.equal(entry.line, undefined);
    assert.deepEqual(entry.event, {
        type: 'UdonException',
        message: 'An exception occurred'
    });
});

test('returns no event for unrecognized lines', () => {
    const entry = new LogReader().read(
        '2026.01.02 03:04:05 Log        -  Something else'
    );
    assert.equal(entry.line.tag, undefined);
    assert.equal(entry.event, undefined);
});

test('saves and restores instance state', () => {
    const reader = new LogReader();
    reader.read(
        '2026.01.02 03:04:05 Debug      -  [Behaviour] Entering Room: Example World'
    );
    const restored = new LogReader(reader.state);
    assert.deepEqual(restored.state, {
        worldName: 'Example World',
        travelingToLocation: undefined
    });
    const left = restored.read(
        '2026.01.02 03:04:08 Debug      -  [Behaviour] OnLeftRoom'
    );
    assert.deepEqual(left.transition, {
        type: 'Left',
        travelingToLocation: undefined
    });
    assert.equal(restored.state.worldName, undefined);
});
