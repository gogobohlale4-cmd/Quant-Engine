use alloy::{primitives::{address, keccak256, Address, Bytes, U256}, providers::{Provider, ProviderBuilder}, rpc::types::Filter, sol, sol_types::SolCall};
use std::sync::{Arc, RwLock};
sol! {
    #[sol(rpc)]
    interface IMulticall3 {
        struct Call { address target; bytes callData; }
        struct Result { bool success; bytes returnData; }
        function tryBlockAndAggregate(bool requireSuccess, Call[] calldata calls) external payable returns (uint256 blockNumber, bytes32 blockHash, Result[] memory returnData);
    }
    interface IAavePool { function getUserAccountData(address user) external view returns (uint256, uint256, uint256, uint256, uint256, uint256); }
}
#[derive(Clone, Copy, Default)]
pub struct LiqState { pub tracked: usize, pub targets: usize, pub min_hf: f64, pub min_debt: f64 }
fn u256_f64(b: &[u8]) -> f64 {
    if b.len() < 32 { return 0.0; }
    let u = U256::from_be_slice(&b[..32]);
    let l = u.as_limbs();
    if l[2] > 0 || l[3] > 0 { return 1e30; }
    l[0] as f64 + (l[1] as f64) * 18446744073709551616.0
}
pub async fn run_liquidator(shared: Arc<RwLock<LiqState>>) {
    let aave = address!("0xA238Dd80C259a72e81d7e4664a9801593F98d1c5");
    let mc_addr = address!("0xcA11bde05977b3631167028862bE2a173976CA11");
    let b_topic = keccak256("Borrow(address,address,address,uint256,uint8,uint256,uint16)");
    loop {
        if let Ok(url) = "https://base-rpc.publicnode.com".parse() {
            let provider = ProviderBuilder::new().connect_http(url);
            if let Ok(latest) = provider.get_block_number().await {
                let filter = Filter::new().address(aave).event_signature(b_topic).from_block(latest.saturating_sub(10000)).to_block(latest);
                if let Ok(logs) = provider.get_logs(&filter).await {
                    let mut users: Vec<Address> = Vec::new();
                    for lg in logs {
                        if lg.topics().len() >= 3 {
                            let u = Address::from_word(lg.topics()[2]);
                            if !users.contains(&u) { users.push(u); }
                            if users.len() >= 40 { break; }
                        }
                    }
                    if !users.is_empty() {
                        let calls: Vec<IMulticall3::Call> = users.iter().map(|u| {
                            let cd: Bytes = IAavePool::getUserAccountDataCall { user: *u }.abi_encode().into();
                            IMulticall3::Call { target: aave, callData: cd }
                        }).collect();
                        let mc = IMulticall3::new(mc_addr, &provider);
                        if let Ok(ret) = mc.tryBlockAndAggregate(false, calls).call().await {
                            let (mut targets, mut min_hf, mut min_debt) = (0_usize, 999.0_f64, 0.0_f64);
                            for r in &ret.returnData {
                                if !r.success || r.returnData.len() < 192 { continue; }
                                let debt = u256_f64(&r.returnData[32..64]) / 1e8;
                                let hf = u256_f64(&r.returnData[160..192]) / 1e18;
                                if debt < 10.0 { continue; }
                                if hf < 1.0 { targets += 1; }
                                if hf < min_hf { min_hf = hf; min_debt = debt; }
                            }
                            if let Ok(mut g) = shared.write() {
                                *g = LiqState { tracked: users.len(), targets, min_hf, min_debt };
                            }
                        }
                    }
                }
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(4)).await;
    }
}
