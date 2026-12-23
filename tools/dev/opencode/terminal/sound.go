package main

import (
	"encoding/binary"
	"errors"
	"fmt"
	"math"
	"strconv"
	"strings"
	"time"
)

// WordPerch's own sound: 16-bit mono at this rate.
const ourRate = 24000

// silent is the loudest a sample can be and still count as silence, out of 1.
const silent = 0.002

// Request is what the program asked parec or paplay for.
type Request struct {
	Rate     int
	Channels int
	Format   string
	Volume   float64
	// Ahead is how far ahead of the speaker the program may write.
	Ahead time.Duration
	// Raw is false when paplay was given a sound file, whose header then says what is in it.
	Raw  bool
	File string
	// Ends is set for a request that only prints something, such as --version.
	Ends string
}

const (
	defaultAhead = 200 * time.Millisecond
	longestAhead = 2 * time.Second
)

// Options of pacat(1) that take a value, by both of their names.
var valued = map[string]string{
	"-d": "device", "-s": "server", "-n": "client-name", "--device": "device", "--server": "server",
	"--client-name": "client-name", "--stream-name": "stream-name", "--volume": "volume", "--rate": "rate",
	"--format": "format", "--channels": "channels", "--channel-map": "channel-map", "--latency": "latency",
	"--latency-msec": "latency-msec", "--process-time": "process-time", "--process-time-msec": "process-time-msec",
	"--property": "property", "--file-format": "file-format", "--monitor-stream": "monitor-stream",
}

var plain = []string{"-r", "--record", "-p", "--playback", "-v", "--verbose", "--no-remix", "--no-remap",
	"--fix-format", "--fix-rate", "--fix-channels", "--raw", "--passthrough", "--file-format"}

var widths = map[string]int{"u8": 1, "ulaw": 1, "alaw": 1, "s16le": 2, "s16be": 2, "s24le": 3, "s24be": 3,
	"s24-32le": 4, "s24-32be": 4, "s32le": 4, "s32be": 4, "float32le": 4, "float32be": 4}

func format(name string) (string, bool) {
	name = strings.ToLower(name)
	name = strings.TrimSuffix(name, "ne")
	name = strings.TrimSuffix(name, "re")
	switch name {
	case "s16", "s24", "s24-32", "s32", "float32":
		name += "le"
	case "float":
		name = "float32le"
	}
	_, known := widths[name]
	return name, known
}

// understand reads the command line of parec or paplay as pacat(1) documents it.
func understand(arguments []string, plays bool) (Request, error) {
	r := Request{Rate: 44100, Channels: 2, Format: "s16le", Volume: 1, Ahead: defaultAhead, Raw: !plays}
	bytesAhead := 0
	for i := 0; i < len(arguments); i++ {
		argument := arguments[i]
		switch argument {
		case "--version":
			r.Ends = "pacat 17.0\n"
			return r, nil
		case "-h", "--help":
			r.Ends = "WordPerch's sound device\n"
			return r, nil
		case "-", "--":
			continue
		case "--raw":
			r.Raw = true
			continue
		}
		name, value, given := strings.Cut(argument, "=")
		option, takes := valued[name]
		if !given && takes && name != "--file-format" {
			if i++; i == len(arguments) {
				return r, fmt.Errorf("%s needs a value", name)
			}
			value = arguments[i]
		}
		if !takes || (name == "--file-format" && !given) {
			if !strings.HasPrefix(argument, "-") {
				r.File = argument
				continue
			}
			if !contains(plain, argument) {
				return r, fmt.Errorf("%s is not an option pacat documents", argument)
			}
			continue
		}
		if err := r.set(option, value, &bytesAhead); err != nil {
			return r, err
		}
	}
	if bytesAhead > 0 {
		r.Ahead = time.Duration(bytesAhead) * time.Second / time.Duration(r.Rate*r.Channels*widths[r.Format])
	}
	r.Ahead = min(max(r.Ahead, 20*time.Millisecond), longestAhead)
	return r, nil
}

func contains(list []string, text string) bool {
	for _, one := range list {
		if one == text {
			return true
		}
	}
	return false
}

func (r *Request) set(option, value string, bytesAhead *int) error {
	number, err := strconv.Atoi(value)
	switch option {
	case "rate":
		if err != nil || number < 1000 || number > 768000 {
			return fmt.Errorf("%q is not a rate", value)
		}
		r.Rate = number
	case "channels":
		if err != nil || number < 1 || number > 32 {
			return fmt.Errorf("%q is not a number of channels", value)
		}
		r.Channels = number
	case "format":
		name, known := format(value)
		if !known {
			return fmt.Errorf("%q is not a sample format", value)
		}
		r.Format = name
	case "volume":
		if err != nil || number < 0 {
			return fmt.Errorf("%q is not a volume", value)
		}
		// PulseAudio's volumes are cubic: 65536 is as recorded.
		r.Volume = min(math.Pow(float64(number)/65536, 3), 4)
	case "latency":
		if err == nil && number > 0 {
			*bytesAhead = number
		}
	case "latency-msec":
		if err == nil && number > 0 {
			r.Ahead = time.Duration(min(number, 60000)) * time.Millisecond
		}
	}
	return nil
}

func (r Request) frame() int { return widths[r.Format] * r.Channels }

type byteOrder interface {
	binary.ByteOrder
	binary.AppendByteOrder
}

func order(name string) byteOrder {
	if strings.HasSuffix(name, "be") {
		return binary.BigEndian
	}
	return binary.LittleEndian
}

func decode(name string, b []byte) float64 {
	o := order(name)
	switch strings.TrimSuffix(strings.TrimSuffix(name, "le"), "be") {
	case "u8":
		return (float64(b[0]) - 128) / 128
	case "s16":
		return float64(int16(o.Uint16(b))) / 32768
	case "s24":
		if o == binary.BigEndian {
			b = []byte{b[2], b[1], b[0]}
		}
		return float64(int32(uint32(b[0])<<8|uint32(b[1])<<16|uint32(b[2])<<24)) / (1 << 31)
	case "s24-32":
		return float64(int32(o.Uint32(b)<<8)) / (1 << 31)
	case "s32":
		return float64(int32(o.Uint32(b))) / (1 << 31)
	case "float32":
		value := float64(math.Float32frombits(o.Uint32(b)))
		if math.IsNaN(value) {
			return 0
		}
		return value
	case "ulaw":
		x := ^b[0]
		size := (float64(x&0x0f)*8+132)*float64(int(1)<<((x>>4)&7)) - 132
		return signed(size, x&0x80 != 0) / 32768
	case "alaw":
		x := b[0] ^ 0x55
		size := float64(x&0x0f)*16 + 8
		if power := (x >> 4) & 7; power > 0 {
			size = (size + 256) * float64(int(1)<<(power-1))
		}
		return signed(size, x&0x80 == 0) / 32768
	}
	return 0
}

func signed(size float64, negative bool) float64 {
	if negative {
		return -size
	}
	return size
}

func encode(name string, value float64) ([]byte, error) {
	value = min(max(value, -1), 1)
	o, whole := order(name), int32(math.Round(value*(1<<31-1)))
	switch strings.TrimSuffix(strings.TrimSuffix(name, "le"), "be") {
	case "u8":
		return []byte{byte(whole>>24) + 128}, nil
	case "s16":
		return o.AppendUint16(nil, uint16(int16(math.Round(value*32767)))), nil
	case "s32":
		return o.AppendUint32(nil, uint32(whole)), nil
	case "s24-32":
		return o.AppendUint32(nil, uint32(whole>>8)&0xffffff), nil
	case "s24":
		b := []byte{byte(whole >> 8), byte(whole >> 16), byte(whole >> 24)}
		if o == binary.BigEndian {
			b[0], b[2] = b[2], b[0]
		}
		return b, nil
	case "float32":
		return o.AppendUint32(nil, math.Float32bits(float32(value))), nil
	}
	return nil, fmt.Errorf("a microphone in %s is not offered", name)
}

// mono reads whole frames as one channel and returns what is left over.
func (r Request) mono(b []byte) ([]float64, []byte) {
	width, frame := widths[r.Format], r.frame()
	out := make([]float64, 0, len(b)/frame)
	for ; len(b) >= frame; b = b[frame:] {
		sum := 0.0
		for c := range r.Channels {
			sum += decode(r.Format, b[c*width:])
		}
		out = append(out, sum/float64(r.Channels)*r.Volume)
	}
	return out, b
}

func (r Request) bytes(samples []float64) ([]byte, error) {
	out := make([]byte, 0, len(samples)*r.frame())
	for _, sample := range samples {
		one, err := encode(r.Format, sample*r.Volume)
		if err != nil {
			return nil, err
		}
		for range r.Channels {
			out = append(out, one...)
		}
	}
	return out, nil
}

var ours = Request{Rate: ourRate, Channels: 1, Format: "s16le", Volume: 1}

func quiet(samples []float64) bool {
	for _, sample := range samples {
		if math.Abs(sample) > silent {
			return false
		}
	}
	return true
}

// reach is how many samples on each side of a point the resampler looks at.
const reach = 12

// Resampler changes the rate of a stream, one piece at a time, with a windowed sinc. It holds back less than a
// millisecond at the rates used here.
type Resampler struct {
	from, to int
	held     []float64
	// at is the place of the next sample out, in samples of held, as whole/to.
	at int64
}

func resampler(from, to int) *Resampler {
	return &Resampler{from: from, to: to, held: make([]float64, reach)}
}

func (r *Resampler) push(samples []float64) []float64 {
	if r.from == r.to {
		return samples
	}
	r.held = append(r.held, samples...)
	cutoff := min(1, float64(r.to)/float64(r.from))
	out := []float64{}
	for {
		whole := int(r.at / int64(r.to))
		if whole+reach >= len(r.held) {
			break
		}
		part := float64(r.at%int64(r.to)) / float64(r.to)
		sum, weight := 0.0, 0.0
		for i := max(whole-reach+1, 0); i <= whole+reach; i++ {
			x := float64(i-whole) - part
			w := sinc(x*cutoff) * (0.5 + 0.5*math.Cos(math.Pi*x/(reach+1)))
			sum, weight = sum+w*r.held[i], weight+w
		}
		out = append(out, sum/weight)
		r.at += int64(r.from)
	}
	if spare := int(r.at/int64(r.to)) - reach; spare > 0 {
		r.held = append([]float64(nil), r.held[spare:]...)
		r.at -= int64(spare) * int64(r.to)
	}
	return out
}

func sinc(x float64) float64 {
	if x == 0 {
		return 1
	}
	return math.Sin(math.Pi*x) / (math.Pi * x)
}

// header reads the start of a WAV file. It returns how long the header is, or 0 while there is too little to tell.
func (r *Request) header(b []byte) (int, error) {
	if len(b) < 12 {
		return 0, nil
	}
	if string(b[:4]) != "RIFF" || string(b[8:12]) != "WAVE" {
		return 0, errors.New("only WAV files and raw sound can be played")
	}
	at := 12
	for len(b) >= at+8 {
		name, size := string(b[at:at+4]), int(binary.LittleEndian.Uint32(b[at+4:]))
		at += 8
		if name == "data" {
			return at, nil
		}
		if size > 1<<16 {
			return 0, errors.New("the WAV file's header is too long")
		}
		if len(b) < at+size {
			return 0, nil
		}
		if name == "fmt " && size >= 16 {
			if err := r.describe(b[at : at+size]); err != nil {
				return 0, err
			}
		}
		at += size + size%2
	}
	return 0, nil
}

func (r *Request) describe(b []byte) error {
	kind, bits := binary.LittleEndian.Uint16(b), binary.LittleEndian.Uint16(b[14:])
	if kind == 0xfffe && len(b) >= 26 {
		kind = binary.LittleEndian.Uint16(b[24:])
	}
	name := map[[2]uint16]string{{1, 8}: "u8", {1, 16}: "s16le", {1, 24}: "s24le", {1, 32}: "s32le",
		{3, 32}: "float32le", {6, 8}: "alaw", {7, 8}: "ulaw"}[[2]uint16{kind, bits}]
	channels, rate := int(binary.LittleEndian.Uint16(b[2:])), int(binary.LittleEndian.Uint32(b[4:]))
	if name == "" || channels < 1 || channels > 32 || rate < 1000 || rate > 768000 {
		return errors.New("the WAV file holds a kind of sound that can't be played")
	}
	r.Format, r.Channels, r.Rate = name, channels, rate
	return nil
}
