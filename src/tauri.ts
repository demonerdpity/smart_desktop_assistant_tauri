export async function invoke<T>(
  command: string,
  args?: Record<string, unknown>
): Promise<T> {
  const tauri = (window as any).__TAURI__

  const invokeFn =
    tauri?.core?.invoke ??
    tauri?.invoke ??
    (window as any).__TAURI_INVOKE__ ??
    null

  if (typeof invokeFn !== 'function') {
    throw new Error('Tauri invoke API not available')
  }

  return (await invokeFn(command, args)) as T
}

