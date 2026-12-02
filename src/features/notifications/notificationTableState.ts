export function sanitizeNotificationFilters(
    value: unknown,
    allowedTypes: readonly string[]
): string[] {
    const allowedTypeSet = new Set(
        Array.isArray(allowedTypes) ? allowedTypes : []
    );
    if (!Array.isArray(value)) {
        return [];
    }

    return value.filter(
        (type): type is string =>
            typeof type === 'string' && allowedTypeSet.has(type)
    );
}
