// Jenkins: the same tests, packages and image as .github/workflows. A declarative pipeline; nothing secret stands here, credentials are taken by their id.
// Nodes by labels: `linux && docker` (Docker with buildx), `windows && rust` and `macos && rust` (Rust, Python 3; the last two only when asked for).
// Plugins: Pipeline, Git, Credentials Binding, Docker Pipeline, Timestamper. For PostgreSQL the tests start a container of their own.
pipeline {
    agent none
    parameters {
        booleanParam(name: 'TESTS', defaultValue: true, description: 'Run the tests')
        booleanParam(name: 'PACKAGES', defaultValue: false, description: 'Build the packages (always for a tag)')
        booleanParam(name: 'WINDOWS', defaultValue: false, description: 'Packages for Windows: needs a node `windows && rust`')
        booleanParam(name: 'MACOS', defaultValue: false, description: 'Packages for macOS: needs a node `macos && rust`')
        booleanParam(name: 'IMAGE', defaultValue: false, description: 'Build the image of the server (always for a tag)')
        booleanParam(name: 'PUSH', defaultValue: false, description: 'Push the image; only for a tag')
        string(name: 'REGISTRY', defaultValue: 'registry.example.ru', description: 'The registry of images')
        string(name: 'REPOSITORY', defaultValue: 'registr', description: 'The name of the image there')
        string(name: 'REGISTRY_CREDENTIALS', defaultValue: 'registr-registry', description: 'The id of the credentials (name and password) of the registry')
    }
    options {
        timestamps()
        timeout(time: 3, unit: 'HOURS')
        disableConcurrentBuilds(abortPrevious: true)
        buildDiscarder(logRotator(numToKeepStr: '20', artifactNumToKeepStr: '5'))
        skipDefaultCheckout()
    }
    environment {
        CARGO_TERM_COLOR = 'never'
        CARGO_INCREMENTAL = '0'
    }
    stages {
        stage('Test') {
            when { beforeAgent true; expression { params.TESTS } }
            parallel {
                stage('Core and window') {
                    agent { docker { image 'rust:1-trixie'; label 'linux && docker' } }
                    environment { CARGO_HOME = "${WORKSPACE}/.cargo" }
                    steps {
                        checkout scm
                        sh 'cargo build --release --locked' // a test of the studio runs this program
                        sh 'cargo test --release --locked --no-fail-fast'
                        sh 'cd studio && cargo test --release --locked --no-fail-fast'
                    }
                }
                stage('PostgreSQL') {
                    agent { label 'linux && docker' }
                    steps {
                        checkout scm
                        sh '''
                            set -eu
                            net=registr-$BUILD_TAG
                            trap 'docker rm -f "$net-pg" > /dev/null; docker network rm "$net" > /dev/null' EXIT
                            docker network create "$net" > /dev/null
                            docker run -d --name "$net-pg" --network "$net" --network-alias pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=sinov postgres:17 > /dev/null
                            n=0; until docker exec "$net-pg" pg_isready -q -h 127.0.0.1; do n=$((n + 1)); [ $n -lt 60 ]; sleep 1; done
                            docker run --rm --network "$net" --user "$(id -u):$(id -g)" -v "$WORKSPACE:/src" -w /src -e CARGO_HOME=/src/.cargo -e REGISTR_PG=postgres://postgres@pg/sinov rust:1-trixie cargo test --release --locked --features postgres
                        '''
                    }
                }
                stage('Licences') {
                    agent { docker { image 'rust:1-trixie'; label 'linux && docker' } }
                    environment { CARGO_HOME = "${WORKSPACE}/.cargo" }
                    steps {
                        checkout scm
                        sh 'for t in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin; do python3 packaging/third-party.py $t > /dev/null || exit 1; done'
                    }
                }
            }
        }
        stage('Packages') {
            when { beforeAgent true; anyOf { buildingTag(); expression { params.PACKAGES } } }
            parallel {
                stage('Linux') {
                    // Debian 11: the programs start on every system with glibc 2.31 or newer
                    agent { docker { image 'rust:1-bullseye'; label 'linux && docker'; args '-u root' } }
                    environment { CARGO_PROFILE_RELEASE_STRIP = 'true' }
                    steps {
                        checkout scm
                        sh '''
                            set -eu
                            apt-get update && apt-get install -y --no-install-recommends rpm python3 xz-utils
                            git config --global --add safe.directory "$WORKSPACE"
                            v=$(sed -n 's/^version = "\\(.*\\)"/\\1/p' Cargo.toml | head -1)
                            if [ -n "${TAG_NAME:-}" ] && [ "$TAG_NAME" != "v$v" ]; then echo "the tag is $TAG_NAME, Cargo.toml says $v"; exit 1; fi
                            cargo build --release --locked --features postgres
                            (cd studio && cargo build --release --locked)
                            rm -rf dist && packaging/make.sh linux "$(uname -m)" "$v" target/release studio/target/release
                            (cd dist && sha256sum -- * > SHA256SUMS-linux)
                        '''
                        archiveArtifacts artifacts: 'dist/*', fingerprint: true
                    }
                    // what root has made is not left to other builds
                    post { always { sh 'chown -R --reference=. . || true' } }
                }
                stage('Windows') {
                    when { beforeAgent true; expression { params.WINDOWS } }
                    agent { label 'windows && rust' }
                    environment { CARGO_PROFILE_RELEASE_STRIP = 'true'; RUSTFLAGS = '-C target-feature=+crt-static' }
                    steps {
                        checkout scm
                        bat 'cargo build --release --locked --features postgres'
                        dir('studio') { bat 'cargo build --release --locked' }
                        bat 'if exist programs rmdir /s /q programs'
                        bat 'mkdir programs && copy target\\release\\registr.exe programs\\ && copy studio\\target\\release\\registr-studio.exe programs\\'
                        stash name: 'windows', includes: 'programs/*'
                    }
                }
                stage('macOS') {
                    when { beforeAgent true; expression { params.MACOS } }
                    agent { label 'macos && rust' }
                    environment { CARGO_PROFILE_RELEASE_STRIP = 'true'; MACOSX_DEPLOYMENT_TARGET = '11.0' }
                    steps {
                        checkout scm
                        sh '''
                            set -eu
                            v=$(sed -n 's/^version = "\\(.*\\)"/\\1/p' Cargo.toml | head -1)
                            a=$(uname -m); [ "$a" != arm64 ] || a=aarch64
                            cargo build --release --locked --features postgres
                            (cd studio && cargo build --release --locked)
                            rm -rf dist && packaging/make.sh macos "$a" "$v" target/release studio/target/release
                        '''
                        archiveArtifacts artifacts: 'dist/*', fingerprint: true
                    }
                }
            }
        }
        stage('Installer for Windows') {
            when { beforeAgent true; allOf { expression { params.WINDOWS }; anyOf { buildingTag(); expression { params.PACKAGES } } } }
            agent { docker { image 'rust:1-trixie'; label 'linux && docker'; args '-u root' } }
            steps {
                checkout scm
                unstash 'windows'
                sh '''
                    set -eu
                    apt-get update && apt-get install -y --no-install-recommends nsis
                    git config --global --add safe.directory "$WORKSPACE"
                    v=$(sed -n 's/^version = "\\(.*\\)"/\\1/p' Cargo.toml | head -1)
                    rm -rf dist && packaging/make.sh windows x86_64 "$v" programs
                '''
                archiveArtifacts artifacts: 'dist/*', fingerprint: true
            }
            post { always { sh 'chown -R --reference=. . || true' } }
        }
        stage('Image') {
            when { beforeAgent true; anyOf { buildingTag(); expression { params.IMAGE } } }
            agent { label 'linux && docker' }
            environment {
                IMAGE = "${params.REGISTRY}/${params.REPOSITORY}"
            }
            steps {
                checkout scm
                sh '''
                    set -eu
                    v=$(sed -n 's/^version = "\\(.*\\)"/\\1/p' Cargo.toml | head -1)
                    docker build --pull -t "$IMAGE:$v" .
                    deploy/smoke.sh "$IMAGE:$v"
                '''
            }
        }
        stage('Push') {
            when { beforeAgent true; allOf { buildingTag(); expression { params.PUSH } } }
            agent { label 'linux && docker' }
            environment {
                IMAGE = "${params.REGISTRY}/${params.REPOSITORY}"
                REGISTRY = "${params.REGISTRY}"
            }
            steps {
                checkout scm
                withCredentials([usernamePassword(credentialsId: params.REGISTRY_CREDENTIALS, usernameVariable: 'WHO', passwordVariable: 'WORD')]) {
                    sh '''
                        set -eu
                        DOCKER_CONFIG=$(mktemp -d); export DOCKER_CONFIG
                        trap 'rm -rf "$DOCKER_CONFIG"' EXIT
                        v=$(sed -n 's/^version = "\\(.*\\)"/\\1/p' Cargo.toml | head -1)
                        printf %s "$WORD" | docker login --username "$WHO" --password-stdin "$REGISTRY"
                        docker build -t "$IMAGE:$v" .
                        docker push "$IMAGE:$v"
                    '''
                }
            }
        }
    }
}
