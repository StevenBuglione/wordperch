final _username = RegExp(r'^[A-Za-z0-9._-]{3,64}$');

bool validUsername(String name) => _username.hasMatch(name);

bool longEnoughPassword(String password) => password.trim().runes.length >= 15;
