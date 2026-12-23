# The kubelet mounts this image as a read-only volume, so it holds the staged
# artifact and nothing else. Its build context is the output of build_artifact.py.
FROM scratch
COPY . /
