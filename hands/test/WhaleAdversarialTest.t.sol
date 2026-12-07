// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
import {Test} from "forge-std/Test.sol";
import {console2} from "forge-std/console2.sol";
import {WhaleHands, IERC20, IAeroV2} from "../src/WhaleHands.sol";
contract WhaleAdversarialTest is Test {
    address constant USDC = 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913;
    address constant WETH = 0x4200000000000000000000000000000000000006;
    address constant MORPHO = 0xBBBBBbbBBb9cC5e90e3b3Af64bdAF62C37EEFFCb;
    address constant UNI_V3 = 0xd0b53D9277642d899DF5C87A3966A349A798F224;
    address constant AERO_V2 = 0xcDAC0d6c6C59727a65F871236188350531885C43;
    WhaleHands hands;
    function setUp() public { hands = new WhaleHands(); }
    function testFuzz_HostileMarketCrash(uint256 randomWhaleDump, uint256 randomLoanSize) public {
        randomWhaleDump = bound(randomWhaleDump, 10_000e6, 500_000e6);
        randomLoanSize = bound(randomLoanSize, 1_000e6, 150_000e6);
        address hostileWhale = address(0xBAD);
        deal(USDC, hostileWhale, randomWhaleDump);
        vm.startPrank(hostileWhale);
        try IAeroV2(AERO_V2).getAmountOut(randomWhaleDump, USDC) returns (uint256 ethOut) {
            if (ethOut > 0) {
                IERC20(USDC).transfer(AERO_V2, randomWhaleDump);
                IAeroV2(AERO_V2).swap(ethOut, 0, hostileWhale, "");
            }
        } catch {}
        vm.stopPrank();
        WhaleHands.Step[] memory steps = new WhaleHands.Step[](2);
        steps[0] = WhaleHands.Step({kind: 0, pool: UNI_V3, tokenIn: USDC, zeroForOne: false});
        steps[1] = WhaleHands.Step({kind: 1, pool: AERO_V2, tokenIn: WETH, zeroForOne: true});
        try hands.executeArb(USDC, randomLoanSize, 1, steps) {
            uint256 finalBal = IERC20(USDC).balanceOf(address(hands));
            assertEq(finalBal, 0);
        } catch Error(string memory reason) {
            assertTrue(keccak256(bytes(reason)) == keccak256("No profit") || keccak256(bytes(reason)) == keccak256("STF"));
        } catch {
        }
    }
}
