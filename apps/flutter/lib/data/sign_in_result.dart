String? signInResult(String? code, String provider) {
  if (code == null || !RegExp(r'^[a-z_]{1,40}$').hasMatch(code)) return null;
  return switch (code) {
    'signed_in' || 'owner_signed_in' => null,
    'oidc_linked' =>
      'Your $provider account is linked. You can use it to sign in from now on.',
    'oidc_not_linked' =>
      'That $provider account isn’t linked to a reader here yet. Sign in with your WordPerch account, then link it in Settings.',
    'oidc_account_needed' =>
      'Finish your WordPerch account first. If you’re signed out, ask the admin for a sign-in code.',
    'oidc_identity_in_use' =>
      'That $provider account is already linked to another reader.',
    'oidc_role_denied' =>
      'Your $provider account isn’t allowed to use this server. Ask the owner.',
    'oidc_cancelled' => 'Sign-in with $provider was cancelled.',
    'oidc_state_invalid' =>
      'That sign-in expired or was started elsewhere. Try again.',
    'oidc_reader_inactive' => 'Your reader account is paused. Ask the admin.',
    'oidc_unavailable' ||
    'oidc_issuer_mismatch' ||
    'oidc_pkce_unsupported' ||
    'oidc_misconfigured' =>
      '$provider isn’t answering as expected. Try again, or tell the owner.',
    'sign_in_required' => 'Sign in first, then link your $provider account.',
    _ => 'Sign-in with $provider didn’t finish. Try again.',
  };
}
