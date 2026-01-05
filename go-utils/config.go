package goutils

import (
	"fmt"
	"os"
	"strings"
)

const AccessPattern = "batched" // uniform/realworld/conflict/abortable/batched
// const CtxNum = 200              // deprecated
// CtxNum: total number of logical transactions (previously BatchNum * CtxNumPerBatch)
const CtxNum = 1000
const CtxNumPerBatch = 25
const ChainNum = 3    // include coordinator blockchain
const Interval = 3000 // unit: ms

const ProjectDir = "furion"
const CtxNumPerSubmission = 1 // proposer & analyser need to be modified
const ProposeTimeFile = "proposeTime.txt"
const RandSeed = 116
const RandScope = 50  // default 10
const RunWithQueue = false

// GetAbsProjectDir checks if the current working directory is a subdirectory of the project directory "furion",
// and trims the path to that level.
func GetAbsProjectDir() (string, error) {
	currentDir, err := os.Getwd()
	if err != nil {
		return "", fmt.Errorf("function os.Getwd error: %v", err)
	}

	myfcIndex := strings.Index(currentDir, ProjectDir)
	if myfcIndex == -1 {
		return "", fmt.Errorf("the binary should be run in the project dir %s", ProjectDir)
	}

	return currentDir[:myfcIndex+len(ProjectDir)], nil
}
