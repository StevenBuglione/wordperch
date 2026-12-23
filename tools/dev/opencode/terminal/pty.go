package main

import (
	"fmt"
	"os"
	"syscall"
	"unsafe"
)

const (
	rows    = 50
	columns = 160
)

func ioctl(file *os.File, request, value uintptr) error {
	if _, _, errno := syscall.Syscall(syscall.SYS_IOCTL, file.Fd(), request, value); errno != 0 {
		return errno
	}
	return nil
}

// openTerminal makes a pseudo-terminal pair: our end, and the end the program sees.
func openTerminal() (*os.File, *os.File, error) {
	ours, err := os.OpenFile("/dev/ptmx", os.O_RDWR|syscall.O_NOCTTY, 0)
	if err != nil {
		return nil, nil, err
	}
	var number, unlocked uint32
	if err := ioctl(ours, syscall.TIOCGPTN, uintptr(unsafe.Pointer(&number))); err != nil {
		ours.Close()
		return nil, nil, err
	}
	if err := ioctl(ours, syscall.TIOCSPTLCK, uintptr(unsafe.Pointer(&unlocked))); err != nil {
		ours.Close()
		return nil, nil, err
	}
	size := [4]uint16{rows, columns}
	if err := ioctl(ours, syscall.TIOCSWINSZ, uintptr(unsafe.Pointer(&size))); err != nil {
		ours.Close()
		return nil, nil, err
	}
	theirs, err := os.OpenFile(fmt.Sprintf("/dev/pts/%d", number), os.O_RDWR|syscall.O_NOCTTY, 0)
	if err != nil {
		ours.Close()
		return nil, nil, err
	}
	return ours, theirs, nil
}

// start runs the program in the terminal, in a session of its own so that it can all be stopped together.
func start(theirs *os.File, command, environment []string) (int, error) {
	return syscall.ForkExec(command[0], command, &syscall.ProcAttr{
		Env:   environment,
		Files: []uintptr{theirs.Fd(), theirs.Fd(), theirs.Fd()},
		Sys:   &syscall.SysProcAttr{Setsid: true, Setctty: true, Ctty: 0},
	})
}

// reap waits for the program. As the container's first process it also collects whatever the program leaves behind.
func reap(program int) int {
	for {
		var status syscall.WaitStatus
		pid, err := syscall.Wait4(-1, &status, 0, nil)
		switch {
		case err == syscall.EINTR:
		case err != nil:
			return 1
		case pid == program && status.Signaled():
			return 128 + int(status.Signal())
		case pid == program && status.Exited():
			return status.ExitStatus()
		}
	}
}
