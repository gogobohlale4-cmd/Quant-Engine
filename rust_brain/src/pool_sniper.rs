use alloy::{primitives::{address, keccak256, Address, Bytes, U256}, providers::{Provider, ProviderBuilder}, rpc::types::Filter, sol, sol_types::SolCall};
sol! {
    #[sol(rpc)]
    interface IMulticall3 {
        struct Call { address target; bytes callData; }
        struct Result { bool success; bytes returnData; }
        function tryBlockAndAggregate(bool requireSuccess, Call[] calldata calls) external payable returns (uint256 blockNumber, bytes32 blockHash, Result[] memory returnData);
    }
    interface IERC20 { function balanceOf(address a) external view returns (uint256); }
}
fn to_f64(b: &[u8]) -> f64 {
    if b.len() < 32 { return 0.0; }
    let u = U256::from_be_slice(&b[..32]);
    let l = u.as_limbs();
    l[0] as f64 + (l[1] as f64) * 18446744073709551616.0
}
pub async fn run_sniper_scan() -> Result<(), Box<dyn std::error::Error>> {
    let provider = ProviderBuilder::new().connect_http("https://base-rpc.publicnode.com".parse()?);
    let latest = provider.get_block_number().await?;
    let u2_f = address!("0x8909Dc15e40173Ff4699343b6eB8132c65e18eC6");
    let u3_f = address!("0x33128a8fFc17869d156e0Ed3e53158124739E8e5");
    let a2_f = address!("0x420DD381b31aEf6683db6B902084cB0FFECe40Da");
    let ac_f = address!("0x5e7BB104d84c7CB9B682AaC2F3d509f5F406809A");
    let weth = address!("0x4200000000000000000000000000000000000006");
    let usdc = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
    let t_u2 = keccak256("PairCreated(address,address,address,uint256)");
    let t_u3 = keccak256("PoolCreated(address,address,uint24,int24,address)");
    let t_a2 = keccak256("PoolCreated(address,address,bool,address,uint256)");
    let t_ac = keccak256("PoolCreated(address,address,int24,address)");
    let mut cands: Vec<(&str, Address, Address, Address)> = Vec::new();
    let (mut c_u2, mut c_u3, mut c_a2, mut c_ac) = (0, 0, 0, 0);
    for step in 0..4_u64 {
        let to_b = latest.saturating_sub(step * 9000);
        let from_b = latest.saturating_sub((step + 1) * 9000);
        for (dex, fac, top, off) in [("UniV2", u2_f, t_u2, 12_usize), ("UniV3", u3_f, t_u3, 44_usize), ("AeroV2", a2_f, t_a2, 12_usize), ("AeroCL", ac_f, t_ac, 12_usize)] {
            match provider.get_logs(&Filter::new().address(fac).event_signature(top).from_block(from_b).to_block(to_b)).await {
                Ok(logs) => {
                    for lg in logs {
                        if lg.topics().len() >= 3 && lg.data().data.len() >= off + 20 {
                            if dex == "UniV2" { c_u2 += 1; } else if dex == "UniV3" { c_u3 += 1; } else if dex == "AeroV2" { c_a2 += 1; } else { c_ac += 1; }
                            let t0 = Address::from_word(lg.topics()[1]);
                            let t1 = Address::from_word(lg.topics()[2]);
                            let pool = Address::from_slice(&lg.data().data[off..off+20]);
                            if t0 == weth || t1 == weth || t0 == usdc || t1 == usdc { cands.push((dex, pool, t0, t1)); }
                        }
                    }
                }
                Err(e) => println!("[RPC WARN] {} chunk {}: {}", dex, step, e),
            }
        }
    }
    println!("=== UPGRADE #2: 4-FACTORY SNIPER (LAST ~2 HRS ON BASE) ===");
    println!("Raw Pools -> UniV2:{} | UniV3:{} | AeroV2:{} | AeroCL:{} (WETH/USDC: {})", c_u2, c_u3, c_a2, c_ac, cands.len());
    if cands.is_empty() { return Ok(()); }
    let check_n = cands.len().min(150);
    let mut calls = Vec::new();
    for (_, pool, t0, t1) in &cands[..check_n] {
        let base_t = if *t0 == weth || *t0 == usdc { *t0 } else { *t1 };
        let cd: Bytes = IERC20::balanceOfCall { a: *pool }.abi_encode().into();
        calls.push(IMulticall3::Call { target: base_t, callData: cd });
    }
    let mc = IMulticall3::new(address!("0xcA11bde05977b3631167028862bE2a173976CA11"), &provider);
    let ret = mc.tryBlockAndAggregate(false, calls).call().await?;
    let mut funded: Vec<(&str, Address, &str, Address, f64)> = Vec::new();
    for (i, (dex, pool, t0, t1)) in cands[..check_n].iter().enumerate() {
        let r = &ret.returnData[i];
        if !r.success || r.returnData.len() < 32 { continue; }
        let base_t = if *t0 == weth || *t0 == usdc { *t0 } else { *t1 };
        let other = if base_t == *t0 { *t1 } else { *t0 };
        let usd = if base_t == usdc { to_f64(&r.returnData[..32]) / 1e6 } else { (to_f64(&r.returnData[..32]) / 1e18) * 1450.0 };
        if usd >= 100.0 {
            let bsym = if base_t == usdc { "USDC" } else { "WETH" };
            funded.push((dex, *pool, bsym, other, usd));
        }
    }
    funded.sort_by(|a, b| b.4.partial_cmp(&a.4).unwrap_or(std::cmp::Ordering::Equal));
    println!("Total Funded New Pools (>$100): {} (Showing Top 8):", funded.len());
    for (idx, (dex, pool, bsym, other, usd)) in funded.iter().take(8).enumerate() {
        println!("[#{:02}] {} | {} | {}/{} | ~${:.0}", idx+1, dex, pool, bsym, other, usd);
    }
    Ok(())
}
