// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
import {Test} from "forge-std/Test.sol";
import {console2} from "forge-std/console2.sol";
import {WhaleHands, IERC20, IAeroV2} from "../src/WhaleHands.sol";
interface IWETH { function deposit() external payable; }
interface IAaveFull { function supply(address asset, uint256 amount, address onBehalfOf, uint16 referralCode) external; function borrow(address asset, uint256 amount, uint256 interestRateMode, uint16 referralCode, address onBehalfOf) external; }
interface IAddrProv { function getPriceOracle() external view returns (address); }
contract WhaleLiquidatorTest is Test {
    address constant USDC = 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913;
    address constant WETH = 0x4200000000000000000000000000000000000006;
    address constant AAVE = 0xA238Dd80C259a72e81d7e4664a9801593F98d1c5;
    address constant PROV = 0xe20fCBdBfFC4Dd138cE8b2E6FBb6CB49777ad64D;
    address constant AERO_V2 = 0xcDAC0d6c6C59727a65F871236188350531885C43;
    WhaleHands hands;
    function setUp() public { hands = new WhaleHands(); }
    function test_LiveAaveLiquidation() public {
        address borrower = address(0xDEAD1);
        vm.deal(borrower, 10e18);
        vm.startPrank(borrower);
        IWETH(WETH).deposit{value: 10e18}();
        require(IERC20(WETH).approve(AAVE, 10e18), "app");
        IAaveFull(AAVE).supply(WETH, 10e18, borrower, 0);
        IAaveFull(AAVE).borrow(USDC, 10_000e6, 2, 0, borrower);
        vm.stopPrank();
        address whale = address(0xBEEF2);
        vm.deal(whale, 20e18);
        vm.startPrank(whale);
        IWETH(WETH).deposit{value: 20e18}();
        uint256 usdcOut = IAeroV2(AERO_V2).getAmountOut(20e18, WETH);
        require(IERC20(WETH).transfer(AERO_V2, 20e18), "xfer");
        IAeroV2(AERO_V2).swap(0, usdcOut, whale, "");
        vm.stopPrank();
        address oracle = IAddrProv(PROV).getPriceOracle();
        vm.mockCall(oracle, abi.encodeWithSignature("getAssetPrice(address)", WETH), abi.encode(uint256(1140_00000000)));
        WhaleHands.Step[] memory steps = new WhaleHands.Step[](1);
        steps[0] = WhaleHands.Step({kind: 1, pool: AERO_V2, tokenIn: WETH, zeroForOne: true});
        uint256 b0 = IERC20(USDC).balanceOf(address(this));
        hands.executeLiq(USDC, WETH, borrower, 5_000e6, 50e6, steps);
        uint256 profit = (IERC20(USDC).balanceOf(address(this)) - b0) / 1e6;
        console2.log("Aave Debt Covered ($):", uint256(5000));
        console2.log("Liquidation Profit Landed ($):", profit);
        assertGt(profit, 50);
    }
}
