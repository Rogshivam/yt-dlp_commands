pipeline {
    agent any

    options {
        timestamps()
        disableConcurrentBuilds()
        buildDiscarder(logRotator(numToKeepStr: '10'))
    }

    stages {
        stage('Checkout') {
            steps {
                checkout scm
            }
        }

        stage('Build Docker Images') {
            steps {
                dir('ytdlp-website') {
                    sh 'docker compose build'
                }
            }
        }

        stage('Deploy Containers') {
            steps {
                dir('ytdlp-website') {
                    sh 'docker compose up -d --remove-orphans'
                }
            }
        }

        stage('Health Check') {
            steps {
                sh '''
                    for i in $(seq 1 15); do
                        if curl -fsS http://127.0.0.1:8081/api/health | grep -q '"ok":true'; then
                            echo "Backend health check passed"
                            break
                        fi
                        if [ "$i" -eq 15 ]; then
                            echo "Backend health check failed"
                            exit 1
                        fi
                        sleep 2
                    done
                    curl -fsS http://127.0.0.1:3001/ > /dev/null
                    curl -fsS http://127.0.0.1:8081/metrics | grep -q 'ytdlp_up 1'
                    echo "Frontend and Prometheus metrics checks passed"
                '''
            }
        }
    }

    post {
        always {
            sh 'docker image prune -f || true'
        }
    }
}
