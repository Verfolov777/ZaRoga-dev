// Tiny async-runner hook: wraps a promise-returning function with loading +
// error state. Components still own their data, this just removes boilerplate.

import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "./util";
import { toast } from "../store/toast";

export interface AsyncState {
  loading: boolean;
  error: string | null;
}

export function useAsync<A extends unknown[], R>(fn: (...args: A) => Promise<R>) {
  const [state, setState] = useState<AsyncState>({ loading: false, error: null });
  const fnRef = useRef(fn);
  fnRef.current = fn;

  const run = useCallback(async (...args: A): Promise<R | null> => {
    setState({ loading: true, error: null });
    try {
      return await fnRef.current(...args);
    } catch (e) {
      setState({ loading: false, error: errorMessage(e) });
      return null;
    } finally {
      setState((s) => ({ ...s, loading: false }));
    }
  }, []);

  const clearError = useCallback(() => setState((s) => ({ ...s, error: null })), []);

  return { ...state, run, clearError };
}

/** Fire a toast whenever the given async error becomes non-null. */
export function useToastOnError(error: string | null): void {
  useEffect(() => {
    if (error) toast("error", error);
  }, [error]);
}
