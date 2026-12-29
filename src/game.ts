import init, { carrier_maps, jet_maps, start, type Engine } from "./pkg/vector";
import { loadFlight } from "./flight";
import {
  loadCarrierMaterials,
  loadJetMaterials,
  loadMaterials,
} from "./materials";

export type Simulation = Engine;

type Launch = {
  canvas: HTMLCanvasElement;
  hdr: boolean;
  elevation?: Promise<Uint8Array>;
  signal: AbortSignal;
  track<T>(step: number, work: Promise<T>): Promise<T>;
  modelError(): void;
};

export async function loadGame({
  canvas,
  hdr,
  signal,
  track,
  elevation,
  modelError,
}: Launch) {
  const runtime = init();
  const [terrain, flight, jet, ship, tile] = await Promise.all([
    track(0, loadMaterials()),
    track(
      1,
      loadFlight().catch((error) => {
        modelError();
        throw error;
      }),
    ),
    track(
      2,
      runtime.then(() => loadJetMaterials(jet_maps())),
    ),
    track(
      3,
      runtime.then(() => loadCarrierMaterials(carrier_maps())),
    ),
    elevation,
  ]);
  if (signal.aborted) return;
  const sim = await start(canvas, hdr, terrain, jet, ...ship, tile);
  if (signal.aborted) {
    sim.free();
    return;
  }
  return { sim, flight };
}
