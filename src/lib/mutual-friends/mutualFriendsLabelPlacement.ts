export type LabelSide = 'right' | 'left' | 'below' | 'above';

export type LabelPlacementNode = {
    id: string;
    x: number;
    y: number;
    radius: number;
    labelWidth: number;
    priority: number;
};

type Box = { left: number; top: number; right: number; bottom: number };

const LABEL_SIDES: readonly LabelSide[] = ['right', 'left', 'below', 'above'];

function labelBox(
    node: LabelPlacementNode,
    side: LabelSide,
    labelHeight: number,
    margin: number
): Box {
    const offset = node.radius + margin;
    if (side === 'right' || side === 'left') {
        const left =
            side === 'right'
                ? node.x + offset
                : node.x - offset - node.labelWidth;
        return {
            left,
            right: left + node.labelWidth,
            top: node.y - labelHeight / 2,
            bottom: node.y + labelHeight / 2
        };
    }
    const top =
        side === 'below' ? node.y + offset : node.y - offset - labelHeight;
    return {
        left: node.x - node.labelWidth / 2,
        right: node.x + node.labelWidth / 2,
        top,
        bottom: top + labelHeight
    };
}

function boxesOverlap(a: Box, b: Box, gap: number) {
    return (
        a.left < b.right + gap &&
        b.left < a.right + gap &&
        a.top < b.bottom + gap &&
        b.top < a.bottom + gap
    );
}

function boxHitsCircle(box: Box, node: LabelPlacementNode, gap: number) {
    const nearestX = Math.min(Math.max(node.x, box.left), box.right);
    const nearestY = Math.min(Math.max(node.y, box.top), box.bottom);
    const reach = node.radius + gap;
    return (node.x - nearestX) ** 2 + (node.y - nearestY) ** 2 < reach * reach;
}

export function placeNodeLabels(
    nodes: readonly LabelPlacementNode[],
    {
        width,
        height,
        labelHeight,
        margin,
        gap
    }: {
        width: number;
        height: number;
        labelHeight: number;
        margin: number;
        gap: number;
    }
): Map<string, LabelSide> {
    const placements = new Map<string, LabelSide>();
    const placedBoxes: Box[] = [];
    const ordered = [...nodes].sort(
        (left, right) =>
            right.priority - left.priority || left.id.localeCompare(right.id)
    );
    for (const node of ordered) {
        for (const side of LABEL_SIDES) {
            const box = labelBox(node, side, labelHeight, margin);
            if (
                box.left < 0 ||
                box.top < 0 ||
                box.right > width ||
                box.bottom > height ||
                placedBoxes.some((placed) => boxesOverlap(box, placed, gap)) ||
                nodes.some(
                    (other) =>
                        other.id !== node.id && boxHitsCircle(box, other, gap)
                )
            ) {
                continue;
            }
            placements.set(node.id, side);
            placedBoxes.push(box);
            break;
        }
    }
    return placements;
}
