/** Small panels attached to a button close by themselves; dialogs hold work. */
const DIALOG = ':is([role="dialog"], [role="alertdialog"]):not([data-radix-popper-content-wrapper] *)';

export const isDialogOpen = (): boolean => document.querySelector(DIALOG) !== null;
