/** Placeholder until the entity page lands (T-034 Task 4). */
export function EntityPage(props: { entityRef: string }) {
  return (
    <section data-testid="entity-page" data-ref={props.entityRef}>
      <h1>{props.entityRef}</h1>
    </section>
  );
}
