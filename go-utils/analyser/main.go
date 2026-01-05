package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"fmt"
	. "go-utils"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
)

func main() {
	AnalyseLatency()
	AnalyseGasCost()
	AnalyseAbortRate()
	AnalyseMsg()
	AnalyseChainDataSize()
}

func AnalyseGasCost() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("function GetAbsProjectDir error: %v", err))
	}

	// total txs is the CtxNum constant

	// user cost
	var gasSubmittingTxs []int
	for i := 1; i < ChainNum; i++ {
		f, err := os.Open(fmt.Sprintf("%s/client_logs/client-%d.txt", fullProjectDir, i))
		if err != nil {
			panic(fmt.Errorf("function os.Open error: %v", err))
		}
		// scan line by line
		scanner := bufio.NewScanner(f)
		sum := 0
		count := 0
		for scanner.Scan() {
			line := scanner.Text()
			if strings.Contains(line, "gas_used") {
				count += 1
				lineAfterSplit := strings.Split(line, "\"")
				amount, err := strconv.Atoi(lineAfterSplit[1])
				if err != nil {
					panic(fmt.Errorf("function strconv.Atoi error: %v", err))
				}
				sum += amount
			}
		}
		// if count != CtxNum {
		// 	panic(fmt.Sprintf("we only found %d txs in client_%d.txt, while we need %d", count, i, CtxNum))
		// }
		gasSubmittingTxs = append(gasSubmittingTxs, sum)
	}
	fmt.Println(gasSubmittingTxs)
	fmt.Printf("average submitting gas cost: %d\n", Average(gasSubmittingTxs))

	// ibc cost
	// it cost average 25,000 stake to establish ibc connection
	startBalance := 100000000000 - 25000
	exchangeRate := 0.036

	// query the remaining stake of ibc accounts
	var gasHandlingIbc []int
	for i := 1; i < ChainNum; i++ {
		cmd := exec.Command("wasmd", []string{
			"keys", "show", "testkey", "-a",
			"--keyring-backend", "test",
			"--home", fmt.Sprintf("%s/data/ibc-%d", fullProjectDir, i),
		}...)
		var myOutput bytes.Buffer
		cmd.Stdout = &myOutput
		err := cmd.Run()
		if err != nil {
			panic(fmt.Errorf("running cmd %v error: %v", cmd.Args, err))
		}
		testKeyAddress := strings.TrimSpace(myOutput.String())
		cmd = exec.Command("wasmd", []string{
			"query", "bank", "balances", testKeyAddress,
			"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550+i),
			"--home", fmt.Sprintf("%s/data/ibc-%d", fullProjectDir, i),
			"--output", "json",
		}...)
		var myOutput2 bytes.Buffer
		cmd.Stdout = &myOutput2
		err = cmd.Run()
		if err != nil {
			panic(fmt.Errorf("running cmd %v error: %v", cmd.Args, err))
		}
		balanceResult := new(BalanceResult)
		err = json.Unmarshal(myOutput2.Bytes(), balanceResult)
		if err != nil {
			panic(fmt.Errorf("function json.Unmarshal error: %v", err))
		}
		amount := 0
		for _, t := range balanceResult.Balances {
			if t.Denom == "stake" {
				amount, err = strconv.Atoi(t.Amount)
				if err != nil {
					panic(fmt.Errorf("function strconv.Atoi error: %v", err))
				}
				break
			}
		}
		gasHandlingIbc = append(gasHandlingIbc, int(float64(startBalance-amount)/exchangeRate))
	}
	fmt.Println(gasHandlingIbc)
	fmt.Printf("average ibc gas cost: %d\n", Average(gasHandlingIbc))
}

func AnalyseLatency() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("function GetAbsProjectDir error: %v", err))
	}

	// analyse latency
	// queryMsg := `{"my_time_logs":{}}`
	averageOverallLatency := 0
	averageLatency1 := 0
	averageLatency2 := 0
	averageLatency3 := 0
	averageDuration := 0
	latencySlice := []string{}
	for i := 1; i < ChainNum; i++ {
		cmd := exec.Command("wasmd", []string{
			"--home", fmt.Sprintf("%s/data/ibc-%d", fullProjectDir, i),
			"query", "wasm", "contract-state", "smart", "wasm14hj2tavq8fpesdwxxcu44rty3hh90vhujrvcmstl4zr3txmfvw9s0phg4d", `{"my_time_logs":{}}`,
			"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550+i),
			"--output", "json",
		}...)
		output, err := cmd.CombinedOutput()
		if err != nil {
			fmt.Println(cmd.String())
			panic(fmt.Errorf("function cmd.CombinedOutput error: %v", err))
		}
		tl := new(TimeLog)
		// fmt.Printf("%s\n", output)
		err = json.Unmarshal(output, tl)
		if err != nil {
			panic(fmt.Errorf("function json.Unmarshal error: %v", err))
		}
		// assert
		if len(tl.Data.Logs) != CtxNum {
			panic(fmt.Errorf("expect %d logs, got %d", CtxNum, len(tl.Data.Logs)))
		}
		// unit: ms
		start, err := ReadPropseTime(fullProjectDir + "/" + ProposeTimeFile)
		if err != nil {
			panic(fmt.Errorf("function ReadPropseTime error: %v", err))
		}
		overallLatency := 0
		latency1, latency2, latency3 := 0, 0, 0
		var lastFinalizedTime uint64 // last finalized time != last tx finalized time, some earlier tx may be finalized later
		for j := 0; j < CtxNum; j++ {
			sl := strings.Split(tl.Data.Logs[j], ", ")
			fmt.Println(sl)
			submittedTime := start + uint64(j/CtxNumPerBatch)*Interval
			executedTime, err := strconv.ParseUint(sl[2][:len(sl[2])-6], 10, 64)
			if err != nil {
				panic(fmt.Errorf("function strconv.ParseUint error: %v", err))
			}
			voteTime, err := strconv.ParseUint(sl[3][:len(sl[3])-6], 10, 64)
			if err != nil {
				panic(fmt.Errorf("function strconv.ParseUint error: %v", err))
			}
			finalizedTime, err := strconv.ParseUint(sl[4][:len(sl[4])-6], 10, 64)
			if err != nil {
				panic(fmt.Errorf("function strconv.ParseUint error: %v", err))
			}
			if lastFinalizedTime < finalizedTime {
				lastFinalizedTime = finalizedTime
			}
			overallLatency += int(finalizedTime - submittedTime)
			latencySlice = append(latencySlice, strconv.Itoa(int(finalizedTime-submittedTime)))
			latency1 += int(executedTime - submittedTime)
			latency2 += int(voteTime - executedTime)
			latency3 += int(finalizedTime - voteTime)
			fmt.Printf("tx_id: %s, submitted_time: %d, executed_time: %d, finalized_time: %d\n", sl[0], submittedTime/1000, executedTime/1000, finalizedTime/1000)
		}
		overallLatency /= CtxNum
		latency1 /= CtxNum
		latency2 /= CtxNum
		latency3 /= CtxNum
		averageOverallLatency += overallLatency
		averageLatency1 += latency1
		averageLatency2 += latency2
		averageLatency3 += latency3
		fmt.Printf("(blockchain %d) overall latency: %d\n", i, overallLatency)
		fmt.Printf("(blockchain %d) latency of three phases: %d, %d, %d\n", i, latency1, latency2, latency3)
		duration := int((lastFinalizedTime - start) / 1000)
		averageDuration += duration
		fmt.Printf("(blockchain %d) duration: %d\n", i, duration)
	}
	fmt.Printf("average latency: %d\n", averageOverallLatency/(ChainNum-1))
	fmt.Printf("average latency of three phases: %d, %d, %d\n", averageLatency1/(ChainNum-1), averageLatency2/(ChainNum-1), averageLatency3/(ChainNum-1))
	fmt.Printf("average duration: %d\n", averageDuration/(ChainNum-1))
	fmt.Println(strings.Join(latencySlice, ","))
}

func AnalyseLatencyDepre() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("function GetAbsProjectDir error: %v", err))
	}

	// analyse latency
	// queryMsg := `{"my_time_logs":{}}`
	sums := 0
	for i := 1; i < ChainNum; i++ {
		cmd := exec.Command("wasmd", []string{
			"--home", fmt.Sprintf("%s/data/ibc-%d", fullProjectDir, i),
			"query", "wasm", "contract-state", "smart", "wasm14hj2tavq8fpesdwxxcu44rty3hh90vhujrvcmstl4zr3txmfvw9s0phg4d", `{"my_time_logs":{}}`,
			"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550+i),
			"--output", "json",
		}...)
		output, err := cmd.CombinedOutput()
		if err != nil {
			panic(fmt.Errorf("function cmd.CombinedOutput error: %v", err))
		}
		tl := new(TimeLog)
		// fmt.Printf("%s\n", output)
		err = json.Unmarshal(output, tl)
		if err != nil {
			panic(fmt.Errorf("function json.Unmarshal error: %v", err))
		}
		// assert
		if len(tl.Data.Logs) != CtxNum {
			panic(fmt.Errorf("expect %d logs, got %d", CtxNum, len(tl.Data.Logs)))
		}
		// unit: ms
		t, err := ReadPropseTime(fullProjectDir + "/" + ProposeTimeFile)
		if err != nil {
			panic(fmt.Errorf("function ReadPropseTime error: %v", err))
		}
		sum := 0
		for j := 0; j < CtxNum; j++ {
			sl := strings.Split(tl.Data.Logs[j], ",")
			executeTime, err := strconv.ParseUint(sl[1][:len(sl[1])-6], 10, 64)
			if err != nil {
				panic(fmt.Errorf("function strconv.ParseUint error: %v", err))
			}
			submitTime := t + uint64(j)*Interval
			endTime, err := strconv.ParseUint(sl[2][:len(sl[2])-6], 10, 64)
			if err != nil {
				panic(fmt.Errorf("function strconv.ParseUint error: %v", err))
			}
			sum += int(endTime - submitTime)
			fmt.Printf("tx_id: %s, start_time: %d, execute_time: %d, end_time: %d\n", sl[0], submitTime/1000, executeTime/1000, endTime/1000)
		}
		sum /= CtxNum
		sums += sum
		fmt.Printf("sum: %d\n", sum)
	}
	fmt.Printf("average sum: %d\n", sums/(ChainNum-1))
}

func AnalyseAbortRate() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("function GetAbsProjectDir error: %v", err))
	}

	queryMsg := `{"closed_votes":{}}`
	cmd := exec.Command("wasmd", []string{
		"query", "wasm", "contract-state", "smart", "wasm14hj2tavq8fpesdwxxcu44rty3hh90vhujrvcmstl4zr3txmfvw9s0phg4d", queryMsg,
		"--node", fmt.Sprintf("http://127.0.0.1:%d", 26550),
		"--home", fmt.Sprintf("%s/data/ibc-0", fullProjectDir),
		"--output", "json",
	}...)
	output, err := cmd.CombinedOutput()
	if err != nil {
		panic(fmt.Errorf("function cmd.CombinedOutput error: %v", err))
	}
	outputAsStr := string(output)
	fmt.Printf("output string: %s\n", outputAsStr)
	trueNum := len(strings.Split(outputAsStr, "true")) - 1
	falseNum := len(strings.Split(outputAsStr, "false")) - 1
	fmt.Printf("%d-%d\n", trueNum, falseNum)
}

func AnalyseMsg() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("function GetAbsProjectDir error: %v", err))
	}

	sum := 0
	for i := 1; i < ChainNum; i++ {
		logPath := fmt.Sprintf("%s/relayer_logs/mypath0-%d.log", fullProjectDir, i)
		count, err := CountSuccessfulLines(logPath)
		if err != nil {
			panic(fmt.Sprintf("function CountSuccessfulLines error: %v", err))
		}
		fmt.Printf("(blockchain %d) Successful relayered msg count of chain %d: %d\n", i, i, count)
		sum += count
	}
	fmt.Printf("Average successful relayered msg count: %d\n", sum/(ChainNum-1))
}

func CountSuccessfulLines(logPath string) (int, error) {
	file, err := os.Open(logPath)
	if err != nil {
		return 0, err
	}
	defer file.Close()

	scanner := bufio.NewScanner(file)
	count := 0

	for scanner.Scan() {
		line := scanner.Text()
		if strings.Contains(line, "Successful") {
			count++
		}
	}

	if err := scanner.Err(); err != nil {
		return 0, err
	}

	return count, nil
}

func AnalyseChainDataSize() {
	fullProjectDir, err := GetAbsProjectDir()
	if err != nil {
		panic(fmt.Sprintf("GetAbsProjectDir error: %v", err))
	}

	dbDirs := []string{
		"application.db",
		"blockstore.db",
		"evidence.db",
		"state.db",
		"tx_index.db",
		"snapshots",
	}

	// 用于累计所有链的大小
	totalSize := make(map[string]int64)
	for _, dir := range dbDirs {
		totalSize[dir] = 0
	}

	chainCount := 0

	for i := 1; i < ChainNum; i++ {
		fmt.Printf("==== Blockchain %d ====\n", i)
		chainPath := fmt.Sprintf("%s/data/ibc-%d/data", fullProjectDir, i)

		for _, dir := range dbDirs {
			targetPath := filepath.Join(chainPath, dir)

			size, err := DirSize(targetPath)
			if err != nil {
				fmt.Printf("  %s: error: %v\n", dir, err)
				continue
			}

			fmt.Printf("  %s size: %.2f MB\n", dir, float64(size)/1024/1024)
			totalSize[dir] += size
		}

		chainCount++
		fmt.Println()
	}

	// 打印平均值
	fmt.Println("==== Average Size Across Chains ====")
	for _, dir := range dbDirs {
		avg := totalSize[dir] / int64(chainCount)
		fmt.Printf("  %s average size: %.2f MB\n",
			dir, float64(avg)/1024/1024)
	}
}

func DirSize(path string) (int64, error) {
	var size int64 = 0

	err := filepath.Walk(path, func(_ string, info os.FileInfo, err error) error {
		if err != nil {
			return err
		}
		if !info.IsDir() {
			size += info.Size()
		}
		return nil
	})

	return size, err
}


type TimeLog struct {
	Data struct {
		Logs []string `json:"logs"`
	} `json:"data"`
}

// unit: ms
func ReadPropseTime(path string) (uint64, error) {
	content, err := os.ReadFile(path)
	if err != nil {
		return 0, fmt.Errorf("function os.OpenFile error: %v", err)
	}
	contentStr := string(content)
	proposeStartTime, err := strconv.ParseUint(contentStr[:len(contentStr)-6], 10, 64)
	if err != nil {
		return 0, fmt.Errorf("function strconv.ParseUint error: %v", err)
	}
	// fmt.Println("propose start time:", proposeStartTime)
	return proposeStartTime, nil
}

type BalanceResult struct {
	Balances []struct {
		Denom  string `json:"denom"`
		Amount string `json:"amount"`
	} `json:"balances"`
	Pagination struct {
		NextKey interface{} `json:"next_key"`
		Total   string      `json:"total"`
	} `json:"pagination"`
}

func Average(nums []int) int {
	sum := 0
	for _, num := range nums {
		sum += num
	}
	return sum / len(nums)
}
