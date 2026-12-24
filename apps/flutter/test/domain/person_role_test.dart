import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/person_role.dart';

void main() {
  test('only a different role is a change', () {
    expect(roleChange(isAdmin: false, toAdmin: true), RoleChange.give);
    expect(roleChange(isAdmin: true, toAdmin: false), RoleChange.take);
    expect(roleChange(isAdmin: true, toAdmin: true), null);
    expect(roleChange(isAdmin: false, toAdmin: false), null);
  });

  test('a refusal that has an answer is explained', () {
    expect(roleProblem('last_admin'), RoleProblem.lastAdmin);
    expect(roleProblem('role_needs_sign_in'), RoleProblem.noSignIn);
    expect(roleProblem('owner_required'), null);
  });

  test('an older server and a removed person show no role to change', () {
    expect(roleCanChange(isAdmin: null, active: true), false);
    expect(roleCanChange(isAdmin: false, active: false), false);
    expect(roleCanChange(isAdmin: true, active: false), true);
    expect(roleCanChange(isAdmin: false, active: true), true);
  });
}
