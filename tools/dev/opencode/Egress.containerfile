# Egress allowlist proxy (#154, #157): one static binary, no shell, no base image.
FROM scratch
COPY egress /egress
USER 65534:65534
ENTRYPOINT ["/egress"]
