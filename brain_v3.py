from web3 import Web3
import math
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
USDC = w3.to_checksum_address("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913")
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
CBBTC = w3.to_checksum_address("0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf")
AERO = w3.to_checksum_address("0x940181a94A35A4569E4529A3CDfB74e38FD98631")
DEC = {USDC: 6, WETH: 18, CBBTC: 8, AERO: 18}
SYM = {USDC: "USDC", WETH: "WETH", CBBTC: "cbBTC", AERO: "AERO"}
MC = w3.eth.contract(address=w3.to_checksum_address("0xcA11bde05977b3631167028862bE2a173976CA11"), abi=[{"inputs":[{"type":"bool"},{"components":[{"type":"address"},{"type":"bytes"}],"type":"tuple[]"}],"name":"tryBlockAndAggregate","outputs":[{"type":"uint256"},{"type":"bytes32"},{"components":[{"type":"bool"},{"type":"bytes"}],"type":"tuple[]"}],"stateMutability":"payable","type":"function"}])
AF = w3.to_checksum_address("0x420DD381b31aEf6683db6B902084cB0FFECe40Da")
s_t0 = w3.keccak(text="token0()")[:4]
s_t1 = w3.keccak(text="token1()")[:4]
s_sl = w3.keccak(text="slot0()")[:4]
s_fe = w3.keccak(text="fee()")[:4]
s_rs = w3.keccak(text="getReserves()")[:4]
s_gf = w3.keccak(text="getFee(address,bool)")[:4]
v3p = [("UniV3","0xd0b53D9277642d899DF5C87A3966A349A798F224"),("CakeV3","0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38"),("AeroCL","0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59"),("UniV3","0xfBB6Eed8e7aa03B138556eeDaF5D271A5e1e43ef"),("UniV3","0x8c7080564b5a792a33ef2fd473fba6364d5495e5")]
a2p = [("AeroV2","0xcDAC0d6c6C59727a65F871236188350531885C43"),("AeroV2","0x6cDcb1C4A4D1C3C6d054B27Ac5B77e89eAFb971d"),("AeroV2","0x7f670f78B17dEC44d5Ef68a48740b6f8849cc2e6")]
calls = []
for _, a in v3p:
    ca = w3.to_checksum_address(a)
    calls.extend([(ca, s_t0), (ca, s_t1), (ca, s_sl), (ca, s_fe)])
for _, a in a2p:
    ca = w3.to_checksum_address(a)
    calls.extend([(ca, s_t0), (ca, s_t1), (ca, s_rs), (AF, s_gf + bytes.fromhex("00"*12 + ca[2:] + "00"*32))])
blk, _, res = MC.functions.tryBlockAndAggregate(False, calls).call()
edges = []
for i, (nm, _) in enumerate(v3p):
    k = i * 4
    t0 = w3.to_checksum_address("0x" + res[k][1][12:32].hex())
    t1 = w3.to_checksum_address("0x" + res[k+1][1][12:32].hex())
    sq = int.from_bytes(res[k+2][1][:32], "big")
    fee = int.from_bytes(res[k+3][1][:32], "big") / 1e6
    p01 = ((sq / (2**96)) ** 2) * (10 ** (DEC[t0] - DEC[t1]))
    edges.append((t0, t1, (1 - fee) * p01, f"{nm}({fee*100:.2f}%):{SYM[t0]}->{SYM[t1]}"))
    edges.append((t1, t0, (1 - fee) / p01, f"{nm}({fee*100:.2f}%):{SYM[t1]}->{SYM[t0]}"))
for i, (nm, _) in enumerate(a2p):
    k = 20 + i * 4
    t0 = w3.to_checksum_address("0x" + res[k][1][12:32].hex())
    t1 = w3.to_checksum_address("0x" + res[k+1][1][12:32].hex())
    r0 = int.from_bytes(res[k+2][1][0:32], "big") / (10 ** DEC[t0])
    r1 = int.from_bytes(res[k+2][1][32:64], "big") / (10 ** DEC[t1])
    fee = (int.from_bytes(res[k+3][1][:32], "big") / 10000.0) if (res[k+3][0] and len(res[k+3][1]) >= 32) else 0.0030
    p01 = r1 / r0
    edges.append((t0, t1, (1 - fee) * p01, f"{nm}({fee*100:.2f}%):{SYM[t0]}->{SYM[t1]}"))
    edges.append((t1, t0, (1 - fee) / p01, f"{nm}({fee*100:.2f}%):{SYM[t1]}->{SYM[t0]}"))
best2, best3 = (-999.0, ""), (-999.0, "")
for u1, v1, r1, n1 in edges:
    if u1 != USDC: continue
    for u2, v2, r2, n2 in edges:
        if u2 != v1: continue
        if v2 == USDC and n1.split(":")[0] != n2.split(":")[0]:
            net = (r1 * r2 - 1.0) * 100
            if net > best2[0]: best2 = (net, f"{n1} -> {n2}")
        for u3, v3, r3, n3 in edges:
            if u3 == v2 and v3 == USDC and v2 != USDC:
                net = (r1 * r2 * r3 - 1.0) * 100
                if net > best3[0]: best3 = (net, f"{n1} -> {n2} -> {n3}")
print(f"--- STAGE 2 MULTICALL3 SNAPSHOT | EXACT BLOCK #{blk} ---")
print(f"Best 2-Hop: {best2[0]:+.4f}% | {best2[1]}")
print(f"Best 3-Hop: {best3[0]:+.4f}% | {best3[1]}")
