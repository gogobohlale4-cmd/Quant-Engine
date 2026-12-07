from web3 import Web3
import math, time
w3 = Web3(Web3.HTTPProvider("https://mainnet.base.org"))
USDC = w3.to_checksum_address("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913")
WETH = w3.to_checksum_address("0x4200000000000000000000000000000000000006")
CBBTC = w3.to_checksum_address("0xcbB7C0000aB88B473b1f5aFd9ef808440eed33Bf")
AERO = w3.to_checksum_address("0x940181a94A35A4569E4529A3CDfB74e38FD98631")
DEC = {USDC: 6, WETH: 18, CBBTC: 8, AERO: 18}
SYM = {USDC: "USDC", WETH: "WETH", CBBTC: "cbBTC", AERO: "AERO"}
MC = w3.eth.contract(address=w3.to_checksum_address("0xcA11bde05977b3631167028862bE2a173976CA11"), abi=[{"inputs":[{"type":"bool"},{"components":[{"type":"address"},{"type":"bytes"}],"type":"tuple[]"}],"name":"tryBlockAndAggregate","outputs":[{"type":"uint256"},{"type":"bytes32"},{"components":[{"type":"bool"},{"type":"bytes"}],"type":"tuple[]"}],"stateMutability":"payable","type":"function"}])
AF = w3.to_checksum_address("0x420DD381b31aEf6683db6B902084cB0FFECe40Da")
s_t0, s_t1, s_sl, s_fe, s_rs, s_gf = w3.keccak(text="token0()")[:4], w3.keccak(text="token1()")[:4], w3.keccak(text="slot0()")[:4], w3.keccak(text="fee()")[:4], w3.keccak(text="getReserves()")[:4], w3.keccak(text="getFee(address,bool)")[:4]
v3p = [("UniV3","0xd0b53D9277642d899DF5C87A3966A349A798F224"),("CakeV3","0x72ab388e2e2f6facef59e3c3fa2c4e29011c2d38"),("AeroCL","0xb2cc224c1c9feE385f8ad6a55b4d94E92359DC59"),("UniV3","0xfBB6Eed8e7aa03B138556eeDaF5D271A5e1e43ef"),("UniV3","0x8c7080564b5a792a33ef2fd473fba6364d5495e5"),("AeroCL","0x22aee3699b6a0fed71490c103bd4e5f33e9891d8"),("AeroCL","0x3e66e55e97ce60096f74b7C475e8249f2D31a9fb"),("AeroCL","0x82321f3beb69f503380d6b233857d5c43562e2d0")]
a2p = [("AeroV2","0xcDAC0d6c6C59727a65F871236188350531885C43"),("AeroV2","0x6cDcb1C4A4D1C3C6d054B27Ac5B77e89eAFb971d"),("AeroV2","0x7f670f78B17dEC44d5Ef68a48740b6f8849cc2e6")]
calls = []
for _, a in v3p:
    ca = w3.to_checksum_address(a)
    calls.extend([(ca, s_t0), (ca, s_t1), (ca, s_sl), (ca, s_fe)])
for _, a in a2p:
    ca = w3.to_checksum_address(a)
    calls.extend([(ca, s_t0), (ca, s_t1), (ca, s_rs), (AF, s_gf + bytes.fromhex("00"*12 + ca[2:] + "00"*32))])
print("--- STAGE 2 LIVE WATCH (10 SCANS) ---")
for step in range(10):
    blk, _, res = MC.functions.tryBlockAndAggregate(False, calls).call()
    edges = []
    ok_pools = 0
    for i, (nm, _) in enumerate(v3p):
        k = i * 4
        if not (res[k][0] and res[k+1][0] and res[k+2][0] and res[k+3][0]) or min(len(res[k][1]), len(res[k+1][1]), len(res[k+2][1]), len(res[k+3][1])) < 32: continue
        t0 = w3.to_checksum_address("0x" + res[k][1][12:32].hex())
        t1 = w3.to_checksum_address("0x" + res[k+1][1][12:32].hex())
        sq = int.from_bytes(res[k+2][1][:32], "big")
        fee = int.from_bytes(res[k+3][1][:32], "big") / 1e6
        if sq == 0 or t0 not in DEC or t1 not in DEC: continue
        ok_pools += 1
        p01 = ((sq / (2**96)) ** 2) * (10 ** (DEC[t0] - DEC[t1]))
        edges.append((t0, t1, (1 - fee) * p01, f"{nm}({fee*100:.2f}%):{SYM[t0]}->{SYM[t1]}", i))
        edges.append((t1, t0, (1 - fee) / p01, f"{nm}({fee*100:.2f}%):{SYM[t1]}->{SYM[t0]}", i))
    for i, (nm, _) in enumerate(a2p):
        k = len(v3p) * 4 + i * 4
        if not (res[k][0] and res[k+1][0] and res[k+2][0]) or len(res[k][1]) < 32 or len(res[k+1][1]) < 32 or len(res[k+2][1]) < 64: continue
        t0 = w3.to_checksum_address("0x" + res[k][1][12:32].hex())
        t1 = w3.to_checksum_address("0x" + res[k+1][1][12:32].hex())
        r0 = int.from_bytes(res[k+2][1][0:32], "big") / (10 ** DEC[t0])
        r1 = int.from_bytes(res[k+2][1][32:64], "big") / (10 ** DEC[t1])
        fee = (int.from_bytes(res[k+3][1][:32], "big") / 10000.0) if (res[k+3][0] and len(res[k+3][1]) >= 32) else 0.0030
        if r0 == 0 or r1 == 0 or t0 not in DEC or t1 not in DEC: continue
        ok_pools += 1
        p01 = r1 / r0
        pid = len(v3p) + i
        edges.append((t0, t1, (1 - fee) * p01, f"{nm}({fee*100:.2f}%):{SYM[t0]}->{SYM[t1]}", pid))
        edges.append((t1, t0, (1 - fee) / p01, f"{nm}({fee*100:.2f}%):{SYM[t1]}->{SYM[t0]}", pid))
    best = (-999.0, "")
    for u1, v1, r1, n1, p1 in edges:
        if u1 != USDC: continue
        for u2, v2, r2, n2, p2 in edges:
            if u2 != v1 or p2 == p1: continue
            if v2 == USDC:
                net = (r1 * r2 - 1.0) * 100
                if net > best[0]: best = (net, f"{n1} -> {n2}")
            for u3, v3, r3, n3, p3 in edges:
                if u3 == v2 and v3 == USDC and v2 != USDC and p3 != p2:
                    net = (r1 * r2 * r3 - 1.0) * 100
                    if net > best[0]: best = (net, f"{n1} -> {n2} -> {n3}")
    tag = "FIRE!" if best[0] > 0.01 else "WAIT "
    print(f"[{step+1:02d}] Blk #{blk} ({ok_pools} pools) | {tag} | {best[0]:+.4f}% | {best[1]}")
    time.sleep(1)
