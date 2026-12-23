/**
 * Tells whether a request is still the newest, as answers can arrive out of
 * order. Call the result when sending; call what that returns on the answer.
 */
export function latestOnly(): () => () => boolean {
  let newest = 0;
  return () => {
    const request = ++newest;
    return () => request === newest;
  };
}
