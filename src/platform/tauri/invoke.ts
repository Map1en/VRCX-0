import {
    invoke,
    type InvokeArgs,
    type InvokeOptions
} from '@tauri-apps/api/core';

export async function invokeTauri<TReturn = unknown>(
    command: string,
    args?: InvokeArgs,
    options?: InvokeOptions
): Promise<TReturn> {
    return invoke<TReturn>(command, args, options);
}
