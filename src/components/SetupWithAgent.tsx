// "Set up with your agent": the words to give an agent, or the way to connect one.
import { useEffect, useState } from "react";
import * as api from "../api";
import { PlaceLink } from "./Facts";
import { Btn, Section } from "./ReviewParts";

export const AGENT_ASK = "Set up Retro for me. Use the lydra command or its MCP tools: start with setup show.";

export function SetupWithAgent({ onAgents }: { onAgents: () => void }) {
  /** Null until the agent apps are read. The request also works when that read fails. */
  const [connected, setConnected] = useState<boolean | null>(null);
  const [result, setResult] = useState<boolean | null>(null);
  useEffect(() => {
    api.hubAgents(null).then((a) => setConnected(!!a?.some((x) => !x.legacy)), () => setConnected(true));
  }, []);
  return (
    <Section title="Set up with your agent">
      <p>{connected === false ? "Connect an agent app first. Then give it a request that sets up Retro."
        : "Paste a request to your agent. It asks you about each choice, and you approve them once in Needs You."}</p>
      {connected !== false && (
        <>
          <div className="acts">
            <Btn off={connected === null} onClick={() => void navigator.clipboard.writeText(AGENT_ASK).then(() => setResult(true), () => setResult(false))}>Copy request</Btn>
            {result !== null && <span className={`result ${result ? "ok" : "bad"}`} role="status">{result ? "Copied. Paste it to your agent." : "Could not copy. Select the text below and copy it."}</span>}
          </div>
          {result === false && <p className="box mono">{AGENT_ASK}</p>}
        </>
      )}
      {connected === false && <PlaceLink onClick={onAgents}>Connect an agent app</PlaceLink>}
    </Section>
  );
}
