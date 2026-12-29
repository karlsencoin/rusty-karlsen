// @ts-ignore
globalThis.WebSocket = require("websocket").w3cwebsocket; // W3C WebSocket module shim

const karlsen = require("../../../../nodejs/karlsen");
const { RpcClient, Encoding, Resolver } = karlsen;

karlsen.initConsolePanicHook();

// Usage: node get-block-reward.js [block hash]
// The node must hold the block, i.e. pruned nodes only know recent blocks.
let blockHash = process.argv[2];

(async () => {
  const rpc = new RpcClient({
    url: undefined,
    encoding: Encoding.Borsh,
    resolver: new Resolver(),
    networkId: "mainnet",
  });

  console.log("Resolving RPC endpoint...");
  await rpc.connect();
  console.log(`Connected to ${rpc.url}`);

  try {
    if (!blockHash) {
      // Use a selected parent of the sink, since the sink itself has not been merged yet
      const { sink } = await rpc.getSink();
      const { block } = await rpc.getBlock({ hash: sink, includeTransactions: false });
      blockHash = block.verboseData.selectedParentHash;
    }

    console.log("Querying block reward for block:", blockHash);

    const rewardInfo = await rpc.getBlockRewardInfo({
      hash: blockHash,
    });

    console.log({ rewardInfo });
  } finally {
    await rpc.disconnect();
    console.log("bye!");
  }
})().catch((err) => {
  console.error("GetBlockRewardInfo example failed:", err);
  process.exitCode = 1;
});
