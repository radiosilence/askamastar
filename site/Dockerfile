# askamastar.radiosilence.dev as a container. It packages a binary that is built outside it: CI builds one for each
# architecture (.github/workflows/site.yml) and gives this a directory with <arch>/askamastar-site in it.
#
# No CA bundle: the only requests that the site makes are to the API of its bookshop, which it serves itself.

FROM scratch

ARG TARGETARCH

# An artifact does not keep the executable bit.
COPY --chmod=755 ${TARGETARCH}/askamastar-site /askamastar-site

EXPOSE 3000
ENV BIND_ADDR=0.0.0.0:3000

USER 65532:65532

LABEL org.opencontainers.image.title="askamastar-site"
LABEL org.opencontainers.image.description="askamastar.radiosilence.dev"
LABEL org.opencontainers.image.licenses="MIT OR Apache-2.0"
LABEL org.opencontainers.image.source="https://github.com/radiosilence/askamastar"

ENTRYPOINT ["/askamastar-site"]
