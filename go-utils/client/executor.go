package main

import (
	"bytes"
	"fmt"

	. "go-utils"
	"os/exec"
	"strings"
	"sync"
	"time"
)

const gasLimit = "200000000" // original_setting: 2000w

type Executor struct {
	chainId    int
	projectDir string
	msgChan    <-chan string
	logChan    chan<- []byte
}

func NewExecutor(chainId int, projectDir string, msgChan <-chan string, logChan chan<- []byte) *Executor {
	ex := &Executor{
		chainId:    chainId,
		projectDir: projectDir,
		msgChan:    msgChan,
		logChan:    logChan,
	}
	return ex
}

func (ex *Executor) Run() {
	var wg sync.WaitGroup
	// number of batches to process
	numBatches := (CtxNum + CtxNumPerBatch - 1) / CtxNumPerBatch
	wg.Add(numBatches)
	for i := 0; i < numBatches; i++ {
		msg := <-ex.msgChan
		args := []string{
			"--home", fmt.Sprintf("%s/data/ibc-%d", ex.projectDir, ex.chainId),
			"tx", "wasm", "execute", "wasm14hj2tavq8fpesdwxxcu44rty3hh90vhujrvcmstl4zr3txmfvw9s0phg4d",
			msg,
			"--gas-prices", "0.025stake", "--gas", gasLimit, "--gas-adjustment", "1.1",
			"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550+ex.chainId),
			"--chain-id", fmt.Sprintf("ibc-%d", ex.chainId),
			"--from", "user",
			"--broadcast-mode", "block",
			"-y",
			"--keyring-backend", "test",
			"--sequence", fmt.Sprintf("%d", i+2),
		}
		go func() {
			success := ExecuteWithRetry("wasmd", args, ex.logChan, 1)
			if !success {
				time.Sleep(3 * time.Second) // we'll wait for log written to file
				panic(fmt.Errorf("function ExecuteUntilSuccess error after trying many time of executing cmd: %s %s", "wasmd", strings.Join(args, " ")))
			}
			wg.Done()
		}()
	}
	wg.Wait()
}

func (ex *Executor) RunWithQueue() {
	var wg sync.WaitGroup
	numBatches := (CtxNum + CtxNumPerBatch - 1) / CtxNumPerBatch
	wg.Add(numBatches)
	msgQueue := make(map[string][]string)
	count := 0
	// create buffered channel
	doneCh := make(chan string, 500)
	for {
		select {
		case msg, _ := <-ex.msgChan:
			// analyse msg
			// `{"execute_txs":{"fcross_txs":[{"tx_id":%d,"updating_state":%d,"operation":{"credit_balance":{"amount":%d}}}]}}`,
			temp1 := strings.Split(msg, `"updating_state":`)[1]
			addr := strings.Split(temp1, ",")[0]
			queue, ok := msgQueue[addr]
			if ok && len(queue) != 0 {
				// block the tx
				msgQueue[addr] = append(msgQueue[addr], msg)
			} else {
				// instantly execute the tx
				msgQueue[addr] = []string{msg}
				count += 1
				go func() {
					ex.execute(msg, count+1)
					doneCh <- addr
					wg.Done()
				}()
			}
		case addr, _ := <-doneCh:
			// execute the next addr tx, if exist
			queue, ok := msgQueue[addr]
			if ok && len(queue) != 0 {
				updatedQueue := queue[1:]
				msgQueue[addr] = updatedQueue
				if len(updatedQueue) != 0 {
					count += 1
					msg := updatedQueue[0]
					go func() {
						ex.execute(msg, count+1)
						doneCh <- addr
						wg.Done()
					}()
				}
			} else {
				panic("unexpected!")
			}
		}
		if count >= numBatches {
			break
		}
		// time.Sleep(200 * time.Millisecond) // prevent consecutively propose that may interupt the sequence
	}
	wg.Wait()
}

func (ex *Executor) execute(msg string, sequence int) {
	args := []string{
		"--home", fmt.Sprintf("%s/data/ibc-%d", ex.projectDir, ex.chainId),
		"tx", "wasm", "execute", "wasm14hj2tavq8fpesdwxxcu44rty3hh90vhujrvcmstl4zr3txmfvw9s0phg4d",
		msg,
		"--gas-prices", "0.025stake", "--gas", "20000000", "--gas-adjustment", "1.1",
		"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550+ex.chainId),
		"--chain-id", fmt.Sprintf("ibc-%d", ex.chainId),
		"--from", "user",
		"--broadcast-mode", "block",
		"-y",
		"--keyring-backend", "test",
		// "--sequence", fmt.Sprintf("%d", sequence),
	}
	success := ExecuteWithRetry("wasmd", args, ex.logChan, 9999)
	if !success {
		time.Sleep(3 * time.Second) // we'll wait for log written to file
		panic(fmt.Errorf("function execute error after trying executing cmd: %s %s", "wasmd", strings.Join(args, " ")))
	}
}

func ExecuteWithRetry(cmdName string, cmdArgs []string, logChan chan<- []byte, maxTry int) bool {
	for i := 0; i < maxTry; i++ {
		cmd := exec.Command(cmdName, cmdArgs...)
		output, err := cmd.CombinedOutput()
		if err != nil {
			panic(fmt.Errorf("function cmd.CombinedOutput error when execute cmd: %s %v\nerror: %v\ncombinedOutput:%s", cmdName, cmdArgs, err, output))
		}
		if RunWithQueue && (bytes.Contains(output, []byte("mismatch")) || bytes.Contains(output, []byte("occupied"))) {

		} else {
			logChan <- append([]byte(fmt.Sprintf("execution logs of cmd (the %dth time) <%s %s>:\n", i+1, cmdName, strings.Join(cmdArgs, " "))), output...)
		}
		// logChan <- append([]byte(fmt.Sprintf("execution logs of cmd (the %dth time) <%s %s>:\n", i+1, cmdName, strings.Join(cmdArgs, " "))), output...)

		// analyse
		if bytes.Contains(output, []byte("fail")) || bytes.Contains(output, []byte("mismatch")) {
			// fail, sleep and retry
			time.Sleep(200 * time.Millisecond)
			continue
		} else {
			return true
		}
	}
	return false
}
