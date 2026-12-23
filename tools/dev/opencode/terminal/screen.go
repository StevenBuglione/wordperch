package main

import (
	"strconv"
	"strings"
	"unicode/utf8"
)

// Screen keeps what the program shows, just well enough to look for whole phrases in it.
type Screen struct {
	cells    [rows][columns]rune
	row, col int
	pending  []byte
	// Reply is what a terminal answers when a program asks about it.
	Reply func(string)
	// Progress is called with the state of the terminal's progress bar (OSC 9;4).
	Progress func(int)
}

func (s *Screen) clamp() {
	s.row = min(max(s.row, 0), rows-1)
	s.col = min(max(s.col, 0), columns-1)
}

func (s *Screen) erase(fromRow, fromCol, toRow, toCol int) {
	for r := fromRow; r <= toRow; r++ {
		first, last := 0, columns-1
		if r == fromRow {
			first = fromCol
		}
		if r == toRow {
			last = toCol
		}
		for c := first; c <= last; c++ {
			s.cells[r][c] = 0
		}
	}
}

func (s *Screen) feedLine() {
	if s.row < rows-1 {
		s.row++
		return
	}
	copy(s.cells[:], s.cells[1:])
	s.cells[rows-1] = [columns]rune{}
}

func (s *Screen) put(r rune) {
	if s.col >= columns {
		s.col = 0
		s.feedLine()
	}
	s.cells[s.row][s.col] = r
	s.col++
}

// Write takes what the program printed, which can end anywhere in a character or a control sequence.
func (s *Screen) Write(data []byte) {
	s.pending = append(s.pending, data...)
	for len(s.pending) > 0 {
		used := s.next(s.pending)
		if used == 0 {
			if len(s.pending) > 1<<16 {
				s.pending = nil
			}
			return
		}
		s.pending = s.pending[used:]
	}
}

func (s *Screen) next(b []byte) int {
	switch c := b[0]; {
	case c == 0x1b:
		return s.escape(b)
	case c == '\n':
		s.feedLine()
	case c == '\r':
		s.col = 0
	case c == '\b':
		s.col = max(s.col-1, 0)
	case c == '\t':
		s.col = min((s.col/8+1)*8, columns-1)
	case c < 0x20 || c == 0x7f:
	default:
		if !utf8.FullRune(b) {
			return 0
		}
		r, size := utf8.DecodeRune(b)
		s.put(r)
		return size
	}
	return 1
}

func (s *Screen) escape(b []byte) int {
	if len(b) < 2 {
		return 0
	}
	switch b[1] {
	case '[':
		for i := 2; i < len(b); i++ {
			if b[i] >= 0x40 && b[i] <= 0x7e {
				s.control(string(b[2:i]), b[i])
				return i + 1
			}
		}
		return 0
	case ']', 'P', '_', '^', 'X':
		for i := 2; i < len(b); i++ {
			if b[i] == 0x07 || b[i] == 0x1b && i+1 < len(b) && b[i+1] == '\\' {
				if b[1] == ']' {
					s.command(string(b[2:i]))
				}
				if b[i] == 0x07 {
					return i + 1
				}
				return i + 2
			}
		}
		return 0
	case '(', ')', '#', ' ', '%':
		if len(b) < 3 {
			return 0
		}
		return 3
	}
	return 2
}

func (s *Screen) command(text string) {
	state, found := strings.CutPrefix(text, "9;4;")
	if !found || s.Progress == nil {
		return
	}
	state, _, _ = strings.Cut(state, ";")
	if n, err := strconv.Atoi(state); err == nil {
		s.Progress(n)
	}
}

func (s *Screen) control(text string, final byte) {
	private := strings.TrimLeft(text, "<=>?")
	numbers := []int{}
	for _, part := range strings.Split(private, ";") {
		n, _ := strconv.Atoi(part)
		numbers = append(numbers, min(n, 1<<12))
	}
	n := max(numbers[0], 1)
	if private != text {
		if final == 'u' && text == "?" {
			s.answer("\x1b[?0u")
		}
		if (final == 'h' || final == 'l') && (numbers[0] == 1049 || numbers[0] == 47 || numbers[0] == 1047) {
			s.erase(0, 0, rows-1, columns-1)
			s.row, s.col = 0, 0
		}
		return
	}
	switch final {
	case 'A':
		s.row -= n
	case 'B', 'e':
		s.row += n
	case 'C', 'a':
		s.col += n
	case 'D':
		s.col -= n
	case 'E':
		s.row, s.col = s.row+n, 0
	case 'F':
		s.row, s.col = s.row-n, 0
	case 'G', '`':
		s.col = n - 1
	case 'd':
		s.row = n - 1
	case 'H', 'f':
		s.row, s.col = n-1, 0
		if len(numbers) > 1 {
			s.col = max(numbers[1], 1) - 1
		}
	case 'J':
		s.clamp()
		switch numbers[0] {
		case 0:
			s.erase(s.row, s.col, rows-1, columns-1)
		case 1:
			s.erase(0, 0, s.row, s.col)
		default:
			s.erase(0, 0, rows-1, columns-1)
		}
	case 'K':
		s.clamp()
		switch numbers[0] {
		case 0:
			s.erase(s.row, s.col, s.row, columns-1)
		case 1:
			s.erase(s.row, 0, s.row, s.col)
		default:
			s.erase(s.row, 0, s.row, columns-1)
		}
	case 'X':
		s.clamp()
		s.erase(s.row, s.col, s.row, min(s.col+n, columns)-1)
	case 'L', 'M':
		s.clamp()
		for range min(n, rows) {
			if final == 'M' {
				copy(s.cells[s.row:], s.cells[s.row+1:])
				s.cells[rows-1] = [columns]rune{}
			} else {
				copy(s.cells[s.row+1:], s.cells[s.row:rows-1])
				s.cells[s.row] = [columns]rune{}
			}
		}
	case 'P', '@':
		s.clamp()
		line := &s.cells[s.row]
		n = min(n, columns-s.col)
		if final == 'P' {
			copy(line[s.col:], line[s.col+n:])
			clear(line[columns-n:])
		} else {
			copy(line[s.col+n:], line[s.col:columns-n])
			clear(line[s.col : s.col+n])
		}
	case 'c':
		s.answer("\x1b[?62;c")
	case 'n':
		if numbers[0] == 6 {
			s.answer("\x1b[" + strconv.Itoa(s.row+1) + ";" + strconv.Itoa(s.col+1) + "R")
		}
	}
	s.clamp()
}

func (s *Screen) answer(text string) {
	if s.Reply != nil {
		s.Reply(text)
	}
}

// Text is the screen as words with single spaces, so a phrase is found even where the program wrapped it.
func (s *Screen) Text() string {
	var out strings.Builder
	for r := range rows {
		for c := range columns {
			if cell := s.cells[r][c]; cell == 0 {
				out.WriteByte(' ')
			} else {
				out.WriteRune(cell)
			}
		}
		out.WriteByte(' ')
	}
	return strings.Join(strings.Fields(out.String()), " ")
}
