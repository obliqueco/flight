import { roomPaths, stereoRoom, type Room } from "@strata/engine";

type Space = "cockpit" | "interface";

const rooms = {
  cockpit: {
    speaker: [0.32, -0.16, -0.63],
    walls: [
      [-0.53, 0.53, 0.32, 4600],
      [-0.91, 0.41, 0.46, 7800],
      [-1.32, 0.48, 0.22, 3100],
    ],
  },
  interface: {
    speaker: [0.26, 0.02, -0.58],
    walls: [
      [-1.85, 1.85, 0.28, 3800],
      [-0.39, 1.45, 0.38, 5900],
      [-1.3, 2.4, 0.21, 2800],
    ],
  },
} as const satisfies Record<Space, Room>;

export function localPaths(space: Space, side: -1 | 1) {
  return roomPaths(rooms[space], side);
}

export function listeningSpace(
  ctx: AudioContext,
  output: AudioNode,
  space: Space,
) {
  return stereoRoom(ctx, output, rooms[space], 0.58);
}
