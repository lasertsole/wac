package io.github.lasertsole.wac.sdk;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/**
 * JUnit-free checks for the Java SDK. Run with:
 * {@code java -cp build/classes io.github.lasertsole.wac.sdk.WacTest}
 */
public final class WacTest {

    private static final String UTF8_NAME = "event-\u4e2d\u6587";

    public static void main(String[] args) {
        RecordingHost host = new RecordingHost();
        WacHost.setHost(host);
        if (WacHost.host() != host) {
            throw new AssertionError("WacHost.host() did not return the injected host");
        }

        // log: UTF-8 text reaches the bridge unchanged.
        Wac.log("hello wac");
        assertEq("hello wac", text(host.logBytes), "log");

        // resourceNew: multi-byte UTF-8 encoding and handle forwarding.
        byte[] payload = "ping-\u4e2d".getBytes(StandardCharsets.UTF_8);
        assertEq(42, Wac.resourceNew("ping-\u4e2d"), "resourceNew(String) return");
        assertBytes(payload, host.newBytes, "resourceNew UTF-8");
        assertEq(42, Wac.resourceNew(payload), "resourceNew(byte[]) return");
        assertBytes(payload, host.newBytes, "resourceNew(byte[]) payload");

        // resourceLen / resourceRead / resourceDrop.
        host.lenReturn = 9;
        host.readData = "abcde".getBytes(StandardCharsets.UTF_8);
        host.readReturn = 5;
        host.dropReturn = 1;
        assertEq(9, Wac.resourceLen(42), "resourceLen return");
        assertEq(42, host.lenHandle, "resourceLen handle");
        byte[] target = new byte[9];
        assertEq(5, Wac.resourceRead(42, target), "resourceRead(out) return");
        assertEq(42, host.readHandle, "resourceRead handle");
        assertBytes("abcde".getBytes(StandardCharsets.UTF_8), Arrays.copyOf(target, 5),
                "resourceRead(out) bytes");
        assertBytes("abcde".getBytes(StandardCharsets.UTF_8), Wac.resourceRead(42),
                "resourceRead() whole payload");
        assertEq(1, Wac.resourceDrop(42), "resourceDrop return");
        assertEq(42, host.dropHandle, "resourceDrop handle");

        // ring: write bytes, read bounded bytes.
        byte[] ringInput = "ring-\u6587".getBytes(StandardCharsets.UTF_8);
        host.writeReturn = ringInput.length;
        assertEq(ringInput.length, Wac.ringWrite(ringInput), "ringWrite return");
        assertBytes(ringInput, host.writeBytes, "ringWrite bytes");
        host.ringData = "xy".getBytes(StandardCharsets.UTF_8);
        host.ringReturn = 2;
        assertEq(2, Wac.ringRead(target, 8), "ringRead(out, max) return");
        assertEq(8, host.ringMax, "ringRead max");
        assertBytes("xy".getBytes(StandardCharsets.UTF_8), Arrays.copyOf(target, 2),
                "ringRead(out, max) bytes");
        assertBytes("xy".getBytes(StandardCharsets.UTF_8), Wac.ringRead(8),
                "ringRead(max) bytes");

        // provide / get / call.
        host.provideReturn = 7;
        assertEq(7, Wac.provide("echo", "echoFn"), "provide return");
        assertEq("echo", text(host.provideName), "provide name");
        assertEq("echoFn", text(host.provideExport), "provide export");
        host.getReturn = 11;
        assertEq(11, Wac.get("echo"), "get return");
        assertEq("echo", text(host.getName), "get name");
        host.getReturn = 0;
        assertEq(0, Wac.get("missing"), "get 0 means not ready");
        host.callReturn = 13;
        assertEq(13, Wac.call(11, 42), "call return");
        assertEq(11, host.callService, "call service handle");
        assertEq(42, host.callArg, "call argument handle");

        // effect / on / emit.
        host.effectReturn = 4;
        assertEq(4, Wac.effect("cleanup"), "effect return");
        assertEq("cleanup", text(host.effectExport), "effect export");
        host.onReturn = 5;
        assertEq(5, Wac.on(UTF8_NAME, "onTurn"), "on return");
        assertBytes(UTF8_NAME.getBytes(StandardCharsets.UTF_8), host.onEvent, "on event UTF-8");
        assertEq("onTurn", text(host.onHandler), "on handler");
        Wac.emit(UTF8_NAME, 99);
        assertBytes(UTF8_NAME.getBytes(StandardCharsets.UTF_8), host.emitEvent, "emit event UTF-8");
        assertEq(99, host.emitArg, "emit argument handle");

        System.out.println("WacTest OK");
    }

    /** Records every Flat ABI call and returns configurable handles. */
    static final class RecordingHost implements WacHost.Host {
        byte[] logBytes;
        byte[] newBytes;
        int lenHandle;
        int lenReturn;
        int readHandle;
        byte[] readData = new byte[0];
        int readReturn;
        int dropHandle;
        int dropReturn;
        byte[] writeBytes;
        int writeReturn;
        int ringMax;
        byte[] ringData = new byte[0];
        int ringReturn;
        byte[] provideName;
        byte[] provideExport;
        int provideReturn;
        byte[] getName;
        int getReturn;
        int callService;
        int callArg;
        int callReturn;
        byte[] effectExport;
        int effectReturn;
        byte[] onEvent;
        byte[] onHandler;
        int onReturn;
        byte[] emitEvent;
        int emitArg;

        @Override
        public void log(byte[] message) {
            logBytes = message;
        }

        @Override
        public int resourceNew(byte[] payload) {
            newBytes = payload;
            return 42;
        }

        @Override
        public int resourceLen(int handle) {
            lenHandle = handle;
            return lenReturn;
        }

        @Override
        public int resourceRead(int handle, byte[] out) {
            readHandle = handle;
            int n = Math.min(readData.length, out.length);
            System.arraycopy(readData, 0, out, 0, n);
            return readReturn;
        }

        @Override
        public int resourceDrop(int handle) {
            dropHandle = handle;
            return dropReturn;
        }

        @Override
        public int ringWrite(byte[] data) {
            writeBytes = data;
            return writeReturn;
        }

        @Override
        public int ringRead(byte[] out, int max) {
            ringMax = max;
            int n = Math.min(ringData.length, out.length);
            System.arraycopy(ringData, 0, out, 0, n);
            return ringReturn;
        }

        @Override
        public int provide(byte[] name, byte[] exportName) {
            provideName = name;
            provideExport = exportName;
            return provideReturn;
        }

        @Override
        public int get(byte[] name) {
            getName = name;
            return getReturn;
        }

        @Override
        public int call(int service, int arg) {
            callService = service;
            callArg = arg;
            return callReturn;
        }

        @Override
        public int effect(byte[] exportName) {
            effectExport = exportName;
            return effectReturn;
        }

        @Override
        public int on(byte[] event, byte[] handlerName) {
            onEvent = event;
            onHandler = handlerName;
            return onReturn;
        }

        @Override
        public void emit(byte[] event, int arg) {
            emitEvent = event;
            emitArg = arg;
        }
    }

    private static String text(byte[] bytes) {
        return new String(bytes, StandardCharsets.UTF_8);
    }

    private static void assertEq(int expected, int actual, String what) {
        if (expected != actual) {
            throw new AssertionError(what + ": expected " + expected + " but got " + actual);
        }
    }

    private static void assertEq(String expected, String actual, String what) {
        if (!expected.equals(actual)) {
            throw new AssertionError(what + ": expected " + expected + " but got " + actual);
        }
    }

    private static void assertBytes(byte[] expected, byte[] actual, String what) {
        if (!Arrays.equals(expected, actual)) {
            throw new AssertionError(what + ": expected " + Arrays.toString(expected)
                    + " but got " + Arrays.toString(actual));
        }
    }
}
