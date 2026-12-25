package main

// The words this program and the server say to each other, one JSON object a line, as crates/address-api/src/program.rs
// defines them.

const protocol = 1

type phase string

const (
	starting      phase = "starting"
	signIn        phase = "signIn"
	approve       phase = "approve"
	approvePublic phase = "approvePublic"
	certificate   phase = "certificate"
	checking      phase = "checking"
	ready         phase = "ready"
	inTrouble     phase = "trouble"
)

type trouble string

const (
	serviceUnreachable trouble = "serviceUnreachable"
	signInEnded        trouble = "signInEnded"
	deviceRemoved      trouble = "deviceRemoved"
	certificateLimited trouble = "certificateLimited"
	certificateFailed  trouble = "certificateFailed"
	nameNotFound       trouble = "nameNotFound"
	programStopped     trouble = "programStopped"
	notKept            trouble = "notKept"
)

type reach string

const (
	private reach = "private"
	public  reach = "public"
)

type report struct {
	Phase         phase   `json:"phase"`
	Link          string  `json:"link,omitempty"`
	Origin        string  `json:"origin,omitempty"`
	Trouble       trouble `json:"trouble,omitempty"`
	SignedInUntil int64   `json:"signedInUntil,omitempty"`
}

type hello struct {
	Protocol int `json:"protocol"`
}

type keep struct {
	Name  string  `json:"name"`
	Value *string `json:"value"`
}

type said struct {
	Hello *hello  `json:"hello,omitempty"`
	Now   *report `json:"now,omitempty"`
	Keep  *keep   `json:"keep,omitempty"`
}

type work struct {
	Reach reach             `json:"reach"`
	Name  string            `json:"name"`
	State map[string]string `json:"state"`
}

type told struct {
	Work *work `json:"work"`
	Kept *struct {
		Name string `json:"name"`
	} `json:"kept"`
	Stop *struct {
		Forget bool `json:"forget"`
	} `json:"stop"`
	Refused *string `json:"refused"`
}

type owner struct {
	ID    int64  `json:"id"`
	Login string `json:"login"`
	Name  string `json:"name"`
}

type device struct {
	ID     string `json:"id"`
	Name   string `json:"name"`
	Tagged bool   `json:"tagged"`
	Shared bool   `json:"shared"`
	Owner  *owner `json:"owner"`
}
