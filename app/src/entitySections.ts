import { createResource } from "solid-js";
import { commands, type EntitySections, type EntitySectionView } from "./bindings";
import { unwrap } from "./ipc";

/** Nothing the section needs is missing on this entity (the engine decides). */
export const isAvailable = (s: EntitySectionView) => !s.missing_annotations.length && !s.missing_fields.length;

/** Sections that are on and can show on this entity: the Customize button's "N on". */
export const onCount = (v: EntitySections) => v.sections.filter((s) => s.enabled && isAvailable(s)).length;

/**
 * One entity's sections, loaded once per (ref, version) and shared by the header button, the
 * Customize drawer and the section cards. The result carries the ref it was loaded for, and
 * `loaded` hides it once the page moves on, so nothing runs or saves for the wrong entity.
 */
export function createEntitySections(ref: () => string, version: () => number | undefined) {
  const [sections, { refetch }] = createResource(
    () => ({ ref: ref(), version: version() ?? 0 }),
    async ({ ref }) => ({ ref, view: await unwrap(commands.entitySections(ref)) }),
  );
  return {
    loaded: (): { ref: string; view: EntitySections } | undefined => {
      if (sections.error) return undefined;
      const s = sections.latest;
      return s && s.ref === ref() ? s : undefined;
    },
    error: (): unknown => sections.error,
    refetch: () => void refetch(),
  };
}

export type SectionsData = ReturnType<typeof createEntitySections>;
