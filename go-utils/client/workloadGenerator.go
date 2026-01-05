package main

import (
	"bufio"
	"fmt"
	. "go-utils"
	"math/rand"
	"os"
	"strings"
	"time"
)

type WorkloadGenerator struct {
	chainNum int
	msgChans []chan<- string
	interval int
}

func NewWorkloadGenerator(chainNum int, msgChans []chan<- string, interval int) *WorkloadGenerator {
	pp := &WorkloadGenerator{
		chainNum: chainNum,
		msgChans: msgChans,
		interval: interval,
	}
	return pp
}

func (wg *WorkloadGenerator) Run() {
	// wls := GenerateWorkloads(txNum, pp.chainNum)
	var wls [][]string // wls[numBatches][chainNum-1]
	switch AccessPattern {
	case "batched":
		wls = GenerateBatchedWorkloads()
	default:
		panic("please set correct access pattern!")
	}
	// wls length == number of batches
	numBatches := len(wls)
	for i := 0; i < numBatches; i++ {
		for j := 0; j < wg.chainNum-1; j++ {
			wg.msgChans[j] <- wls[i][j]
		}
		if i != numBatches-1 {
			time.Sleep(time.Duration(wg.interval) * time.Millisecond)
		}
	}
}

func GenerateBatchedWorkloads() [][]string {
	// addrs[2][2802]
	addrDistribution := ComplexAddrToNum()
	fmt.Println(addrDistribution)
	providedChainNum := len(addrDistribution)

	r := rand.New(rand.NewSource(RandSeed))

	logicChainNum := ChainNum - 1

	templates := []string{
		`{"tx_id":%d,"updating_state":%d,"operation":{"credit_balance":{"amount":%d}}}`,
		`{"tx_id":%d,"updating_state":%d,"operation":{"debit_balance":{"amount":%d}}}`,
	}

	// total transactions = CtxNum, split into batches of size CtxNumPerBatch
	totalTx := CtxNum
	numBatches := (totalTx + CtxNumPerBatch - 1) / CtxNumPerBatch
	workloads := make([][]string, 0, numBatches)
	for i := 0; i < numBatches; i++ {
		workload := make([]string, 0, logicChainNum)
		for j := 0; j < logicChainNum; j++ {
			// determine actual batch size for this batch (last batch may be smaller)
			remaining := totalTx - i*CtxNumPerBatch
			batchSize := CtxNumPerBatch
			if remaining < batchSize {
				batchSize = remaining
			}
			batch := make([]string, 0, batchSize)
			for k := 0; k < batchSize; k++ {
				txId := i*CtxNumPerBatch + k + 1 // NOTE: tx_id must start from 1
				batch = append(batch, fmt.Sprintf(templates[r.Intn(len(templates))], txId, addrDistribution[j%providedChainNum][(txId-1)%len(addrDistribution[0])], 1+r.Intn(RandScope)))
			}
			workload = append(workload, fmt.Sprintf(`{"execute_txs":{"fcross_txs":[%s]}}`, strings.Join(batch, ",")))
		}
		workloads = append(workloads, workload)
	}
	// fmt.Println(workloads)
	return workloads
}

// ComplexAddrToNum returns simplified addrs, result[2][2802]
func ComplexAddrToNum() [][]int {
	fRead, err := os.OpenFile("realwroldAddrDistribution.csv", os.O_RDONLY, 0644)
	if err != nil {
		panic(fmt.Errorf("fail in openning file: %v", err))
	}
	defer fRead.Close()
	// 创建 scanner 来逐行读取
	scanner := bufio.NewScanner(fRead)
	// addr=>simpleAddr
	addrMap0, addrMap1 := make(map[string]int), make(map[string]int)
	var count0, count1 int
	var simpleAddr0, simpleAddr1 []int
	for scanner.Scan() {
		line := scanner.Text()
		temp := strings.Split(line, ",")
		simpleAddr, ok := addrMap0[temp[0]]
		if ok {
			simpleAddr0 = append(simpleAddr0, simpleAddr)
		} else {
			// new addr
			addrMap0[temp[0]] = count0
			simpleAddr0 = append(simpleAddr0, count0)
			count0 += 1
		}
		simpleAddr, ok = addrMap1[temp[1]]
		if ok {
			simpleAddr1 = append(simpleAddr1, simpleAddr)
		} else {
			// new addr
			addrMap1[temp[1]] = count1
			simpleAddr1 = append(simpleAddr1, count1)
			count1 += 1
		}
	}
	return [][]int{simpleAddr0, simpleAddr1}
}

func Contain(numSlice []int, n int) bool {
	for _, v := range numSlice {
		if v == n {
			return true
		}
	}
	return false
}
