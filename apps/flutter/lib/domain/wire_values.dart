typedef Json = Map<String, dynamic>;

class ApiFailure implements Exception {
  const ApiFailure(this.status, this.code, {this.wait});
  final int status;
  final Duration? wait;
  final String code;
  bool get libraryRejected =>
      code == 'upstream_key_rejected' ||
      code == 'upstream_credentials_rejected';
  bool get libraryAway =>
      code == 'upstream_unavailable' || code == 'upstream_dns_error';
  bool get signedOut => status == 401 && !libraryRejected;
  bool get unavailable => status == 0 || status >= 500;
  @override
  String toString() => 'WordPerch request failed ($status)';
}

List<Json> items(Json data, String field) =>
    (data[field] as List? ?? const []).cast<Json>();
