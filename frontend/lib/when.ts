/** Runs `load` only when `allowed`, so pages can start every fetch at once in one `Promise.all` and skip the ones the user may not see. */
export async function when<T>(allowed: boolean, load: () => Promise<T>): Promise<T | null> {
  if (!allowed) {
    return null
  }
  return load()
}
