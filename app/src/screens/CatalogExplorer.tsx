/** Placeholder until the explorer lands (T-034 Task 3). */
export function CatalogExplorer(props: { kind: string }) {
  return (
    <section data-testid="catalog-explorer">
      <h1>{props.kind}</h1>
    </section>
  );
}
