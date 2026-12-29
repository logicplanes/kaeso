/** The end of an id, which tells two things apart that the reader may not see by name. */
export const tail = (id: string) => `…${id.slice(-6)}`;
