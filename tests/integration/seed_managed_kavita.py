"""Create scoped fixture readers through a disposable Compose Kavita instance."""
import json
from secrets import token_urlsafe
import sys

from kavita_contract import Kavita, create_libraries, create_reader, opt_out_statistics


def main(port):
    api = Kavita(port)
    api.wait()
    admin = api.call("Account/register", body={
        "username": "fixtureadmin", "email": "fixtureadmin@wordperch.test",
        "password": "Wp!Admin-9-" + token_urlsafe(24),
    })["token"]
    opt_out_statistics(api, admin)
    libraries = create_libraries(api, admin)
    _, alice_key, _ = create_reader(api, admin, "alice", [libraries["Shared"], libraries["Alice Private"]], True)
    _, bob_key, _ = create_reader(api, admin, "bob", [libraries["Shared"], libraries["Bob Private"]], True)
    print(json.dumps({"alice": alice_key, "bob": bob_key}))


if __name__ == "__main__":
    main(int(sys.argv[1]))
