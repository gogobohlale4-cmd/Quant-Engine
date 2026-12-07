from web3 import Web3
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
v3_abi = [{"inputs":[],"name":"slot0","outputs":[{"type":"uint160"},{"type":"int24"},{"type":"uint16"},{"type":"uint16"},{"type":"uint16"},{"type":"uint32"},{"type":"bool"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
a2_abi = [{"inputs":[],"name":"getReserves","outputs":[{"type":"uint256"},{"type":"uint256"},{"type":"uint256"}],"stateMutability":"view","type":"function"},{"inputs":[],"name":"token0","outputs":[{"type":"address"}],"stateMutability":"view","type":"function"}]
u3 = w3.eth.contract(address=w3.to_checksum_address("0xd0b53D9277642d899DF5C87A3966A349A798F224"), abi=v3_abi)
u3_raw = (u3.functions.slot0().call()[0] / (2**96)) ** 2
u3_px = (u3_raw * 1e12) if u3.functions.token0().call() == WETH else (1e12 / u3_raw)
p3 = w3.eth.contract(address=w3.to_checksum_address("0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38"), abi=v3_abi)
p3_raw = (p3.functions.slot0().call()[0] / (2**96)) ** 2
p3_px = (p3_raw * 1e12) if p3.functions.token0().call() == WETH else (1e12 / p3_raw)
a2 = w3.eth.contract(address=w3.to_checksum_address("0xcDAC0d6c6C59727a65F871236188350531885C43"), abi=a2_abi)
res = a2.functions.getReserves().call()
a2_t0 = a2.functions.token0().call()
r_eth = (res[0] / 1e18) if a2_t0 == WETH else (res[1] / 1e18)
r_usdc = (res[1] / 1e6) if a2_t0 == WETH else (res[0] / 1e6)
a2_px = r_usdc / r_eth
pxs = [u3_px, p3_px, a2_px]
gap = ((max(pxs) - min(pxs)) / min(pxs)) * 100
print("--- STAGE 1: 3 LIVE BASE SHOPS ---")
print(f"Uniswap V3 (0.05%): ${u3_px:,.2f}")
print(f"Pancake V3 (0.01%): ${p3_px:,.2f}")
print(f"Aerodrome V2 (x*y=k): ${a2_px:,.2f} | Buckets: {r_eth:,.2f} ETH & ${r_usdc:,.0f} USDC")
print(f"Price Gap Across Shops: {gap:.4f}%")
