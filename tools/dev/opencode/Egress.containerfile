# Egress proxy and key relay (#154, #157, #162): two static binaries and the CA bundle the relay
# verifies OpenRouter against. No shell, no base image.
FROM scratch
COPY egress /egress
COPY relay /relay
COPY ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
USER 65534:65534
ENTRYPOINT ["/egress"]
