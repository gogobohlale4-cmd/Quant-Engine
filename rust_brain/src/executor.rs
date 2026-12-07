use alloy::{network::EthereumWallet, primitives::{address, Address, Bytes, U256}, providers::ProviderBuilder, signers::local::PrivateKeySigner, sol};
use std::env;
sol! {
    #[sol(rpc)]
    interface IWhaleHands {
        struct Step { uint8 kind; address pool; address tokenIn; bool zeroForOne; }
        function executeArb(address borrowToken, uint256 loanAmount, uint256 minProfit, Step[] calldata steps) external;
    }
    #[sol(rpc)]
    interface IERC20 { function balanceOf(address a) external view returns (uint256); function transfer(address to, uint256 amt) external returns (bool); }
    #[sol(rpc)]
    interface IWETH { function deposit() external payable; }
    #[sol(rpc)]
    interface IAeroV2 {
        function getReserves() external view returns (uint256 r0, uint256 r1, uint256 ts);
        function getAmountOut(uint256 amountIn, address tokenIn) external view returns (uint256);
        function swap(uint256 amount0Out, uint256 amount1Out, address to, bytes calldata data) external;
    }
    #[sol(rpc)]
    interface IUniV3 { function slot0() external view returns (uint160 sqrtPriceX96, int24 tick, uint16 obsIdx, uint16 obsCard, uint16 obsCardNext, uint32 feeProto, bool unlocked); }
}
fn to_f64(u: U256) -> f64 { let l = u.as_limbs(); l[0] as f64 + (l[1] as f64) * 18446744073709551616.0 }
pub async fn fire_live_arb(rpc: &str, pk: &str, hands_addr: Address, loan_usd: f64, steps_raw: Vec<(u8, Address, Address, bool)>) -> Result<(), Box<dyn std::error::Error>> {
    let signer: PrivateKeySigner = pk.parse()?;
    let provider = ProviderBuilder::new().wallet(EthereumWallet::from(signer)).connect_http(rpc.parse()?);
    let usdc = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
    let steps: Vec<IWhaleHands::Step> = steps_raw.into_iter().map(|(kind, pool, tokenIn, zeroForOne)| IWhaleHands::Step { kind, pool, tokenIn, zeroForOne }).collect();
    let loan_raw = U256::from((loan_usd * 1e6) as u128);
    let min_p = U256::from(500_000_u128);
    let hands = IWhaleHands::new(hands_addr, &provider);
    hands.executeArb(usdc, loan_raw, min_p, steps.clone()).gas(1_500_000).call().await?;
    let rc = hands.executeArb(usdc, loan_raw, min_p, steps).gas(1_500_000).send().await?.get_receipt().await?;
    println!("[LIVE FIRE] Status: {} | Gas Used: {}", rc.status(), rc.gas_used);
    Ok(())
}
pub async fn run_anvil_exec_test() -> Result<(), Box<dyn std::error::Error>> {
    let rpc = env::var("RPC_URL").unwrap_or_else(|_| "http://127.0.0.1:8545".to_string());
    let pk = env::var("PRIVATE_KEY").unwrap_or_else(|_| "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80".to_string());
    let hands_addr: Address = env::var("HANDS_ADDR")?.parse()?;
    let signer: PrivateKeySigner = pk.parse()?;
    let acct = signer.address();
    let provider = ProviderBuilder::new().wallet(EthereumWallet::from(signer)).connect_http(rpc.parse()?);
    let usdc = address!("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913");
    let weth = address!("0x4200000000000000000000000000000000000006");
    let uni_v3 = address!("0xd0b53D9277642d899DF5C87A3966A349A798F224");
    let aero_v2 = address!("0xcDAC0d6c6C59727a65F871236188350531885C43");
    let dead = address!("0x000000000000000000000000000000000000dEaD");
    let a2 = IAeroV2::new(aero_v2, &provider);
    let u3 = IUniV3::new(uni_v3, &provider);
    let dump = U256::from(80_000_000_000_000_000_000_u128);
    IWETH::new(weth, &provider).deposit().value(dump).send().await?.get_receipt().await?;
    IERC20::new(weth, &provider).transfer(aero_v2, dump).send().await?.get_receipt().await?;
    let out = a2.getAmountOut(dump, weth).call().await?;
    a2.swap(U256::ZERO, out, dead, Bytes::new()).send().await?.get_receipt().await?;
    let sq = to_f64(U256::from(u3.slot0().call().await?.sqrtPriceX96));
    let px_u3 = (sq / 79228162514264337593543950336.0_f64).powi(2) * 1e12;
    let res = a2.getReserves().call().await?;
    let (r_eth, r_usdc) = (to_f64(res.r0) / 1e18, to_f64(res.r1) / 1e6);
    let m = px_u3 * 0.9995 * r_eth * 0.997;
    let loan_usd = ((m * r_usdc).sqrt() - r_usdc).max(0.0) / 0.997;
    let steps = vec![(1_u8, aero_v2, usdc, false), (0_u8, uni_v3, weth, true)];
    let usdc_c = IERC20::new(usdc, &provider);
    let b0 = usdc_c.balanceOf(acct).call().await?;
    fire_live_arb(&rpc, &pk, hands_addr, loan_usd, steps).await?;
    let b1 = usdc_c.balanceOf(acct).call().await?;
    println!("[RUST EXECUTED!] Profit: +${:.2} USDC", to_f64(b1.saturating_sub(b0)) / 1e6);
    Ok(())
}
