import { invokeCommand } from "./ipc";
import type { EchoRequest, EchoResponse } from "../types/ipc";

export async function echo(message: string): Promise<EchoResponse> {
  const request: EchoRequest = { message };
  return invokeCommand<EchoResponse>("example_echo", { request });
}
