enum RoleChange { give, take }

RoleChange? roleChange({required bool isAdmin, required bool toAdmin}) =>
    switch ((isAdmin, toAdmin)) {
      (false, true) => RoleChange.give,
      (true, false) => RoleChange.take,
      _ => null,
    };

enum RoleProblem { lastAdmin, noSignIn }

RoleProblem? roleProblem(String code) => switch (code) {
  'last_admin' => RoleProblem.lastAdmin,
  'role_needs_sign_in' => RoleProblem.noSignIn,
  _ => null,
};

bool roleCanChange({required bool? isAdmin, required bool active}) =>
    isAdmin != null && (active || isAdmin);
