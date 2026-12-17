export async function confirmDialog(message: string): Promise<boolean> {
  try {
    const answer = globalThis.confirm(message) as boolean | Promise<boolean>;
    return (await answer) === true;
  } catch (e) {
    console.warn('[dialog] confirm failed', e);
    return false;
  }
}

export async function alertDialog(message: string): Promise<void> {
  try {
    await (globalThis.alert(message) as void | Promise<void>);
  } catch (e) {
    console.warn('[dialog] alert failed', e);
  }
}
