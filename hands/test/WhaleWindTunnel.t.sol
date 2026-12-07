// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
import {Test} from "forge-std/Test.sol";
import {console2} from "forge-std/console2.sol";
import {WhaleHands, IERC20, IAeroV2} from "../src/WhaleHands.sol";
contract WhaleWindTunnel is Test {
    address constant USDC = 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913;
    address constant WETH = 0x4200000000000000000000000000000000000006;
    address constant MORPHO = 0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb;
    address constant UNI_V3 = 0xd0b53D9277642d899DF5C87A3966A349A798F224;
    address constant AERO_V2 = 0xcDAC0d6c6C59727a65F871236188350531885C43;
    WhaleHands hands;
    function setUp() public { hands = new WhaleHands(); }
    function test_WhaleArb() public {
        uint256 vaultUsdc = IERC20(USDC).balanceOf(MORPHO) / 1e6;
        console2.log("Morpho 0% Vault USDC ($):", vaultUsdc);
        address whale = address(0xBEEF);
        deal(USDC, whale, 150_000e6);
        vm.startPrank(whale);
        uint256 ethOut = IAeroV2(AERO_V2).getAmountOut(150_000e6, USDC);
        require(IERC20(USDC).transfer(AERO_V2, 150_000e6), "Whale xfer");
        IAeroV2(AERO_V2).swap(ethOut, 0, whale, "");
        vm.stopPrank();
        WhaleHands.Step[] memory steps = new WhaleHands.Step[](2);
        steps[0] = WhaleHands.Step({kind: 0, pool: UNI_V3, tokenIn: USDC, zeroForOne: false});
        steps[1] = WhaleHands.Step({kind: 1, pool: AERO_V2, tokenIn: WETH, zeroForOne: true});
        uint256 balBefore = IERC20(USDC).balanceOf(address(this));
        hands.executeArb(USDC, 25_000e6, 1_000e6, steps);
        uint256 profit = (IERC20(USDC).balanceOf(address(this)) - balBefore) / 1e6;
        console2.log("Flash Loan Borrowed ($):", uint256(25000));
        console2.log("Net Profit Landed in Wallet ($):", profit);
        assertGt(profit, 1000);
    }
    function test_KillSwitchReverts() public {
        WhaleHands.Step[] memory steps = new WhaleHands.Step[](2);
        steps[0] = WhaleHands.Step({kind: 0, pool: UNI_V3, tokenIn: USDC, zeroForOne: false});
        steps[1] = WhaleHands.Step({kind: 1, pool: AERO_V2, tokenIn: WETH, zeroForOne: true});
        vm.expectRevert("No profit");
        hands.executeArb(USDC, 10_000e6, 1e6, steps);
    }
}
